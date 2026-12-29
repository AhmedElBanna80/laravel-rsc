//! Tags for Laravel's cache, which has none, and cached functions and components.
//!
//! Each tag has two stamps in the cache, and cached data keeps the stamps it was made
//! with. Another `updated` stamp than the current one means: too old to show. Another
//! `revalidated` stamp means: show it, and make it again. So changing one stamp reaches
//! all data with the tag, in every store that Laravel has.
//!
//! What is made inside something cached passes its tags and its time on to it.
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::future::BoxFuture;
use laravel::cache;
use laravel::time::{ExactDuration, SignedDuration, Span};
use laravel::Result;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::once::Store;

/// Ten years. Data whose stamps are lost is made again, so this only has to be long.
const STAMP_LIFE: Duration = Duration::from_secs(10 * 365 * 24 * 60 * 60);
/// While data is made again in the background, for how long others leave it alone.
const LOCK_LIFE: Duration = Duration::from_secs(60);

/// Data from Laravel's cache, or from `make` when it is not there. Like Laravel's
/// `cache::remember`, but [`update_tag`] and [`revalidate_tag`] expire all data that has
/// one of the `tags`. For what Next.js does with `'use cache'` and `cacheTag`.
///
/// ```ignore
/// let films = cached("films:drama", ["films"], 10.minutes(), async || {
///     Film::query().filter(Film::genre.eq("drama")).get().await
/// })
/// .await?;
/// ```
///
/// **Everything that the data depends on belongs in the key**, above all who is signed
/// in: every visitor who uses the same key gets the same data.
///
/// `make` may run after the response, so it owns what it uses.
///
/// [`use_cache`](crate::use_cache) does the same with a key it makes itself.
///
/// Do not call it in a database transaction that has changed the data: others would get
/// what may still be rolled back. If the database has read replicas, let `make` read from
/// the write connection, because a replica may still have the old data after an update.
///
/// # Errors
///
/// Fails when the cache cannot be read or written, or with the error of `make`, which is
/// not kept.
pub async fn cached<T, F, Fut>(
    key: &str,
    tags: impl IntoIterator<Item = impl AsRef<str>>,
    life: impl Into<CacheLife>,
    make: F,
) -> Result<T>
where
    T: Serialize + DeserializeOwned + Send + 'static,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = Result<T>> + Send + 'static,
{
    let place = Place {
        key: key.to_owned(),
        name: key.to_owned(),
        arguments: String::new(),
        tags: tags
            .into_iter()
            .map(|tag| tag.as_ref().to_owned())
            .collect(),
        life: Some(life.into()),
        store: None,
        of: Of::Everyone,
    };
    find_or_make(place, make).await
}

/// How long something cached lives, as with Next.js's `cacheLife`. For [`cache_life`] and
/// [`cached`].
///
/// A single time, such as `10.minutes()`, is until when it is shown. With
/// [`CacheLife::new`], and with the ready-made ones, there is a time before that, after
/// which it is still shown but made again in the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheLife {
    revalidate: Option<Duration>,
    expire: Duration,
}

impl CacheLife {
    /// Without a call of [`cache_life`]: made again after 15 minutes, shown for a day at
    /// most. In Next.js it is shown forever, but Laravel's stores would then never drop it.
    pub const DEFAULT: Self = Self::seconds(15 * 60, 24 * 60 * 60);
    /// Made again after a second, shown for a minute at most.
    pub const SECONDS: Self = Self::seconds(1, 60);
    /// Made again after a minute, shown for an hour at most.
    pub const MINUTES: Self = Self::seconds(60, 60 * 60);
    /// Made again after an hour, shown for a day at most.
    pub const HOURS: Self = Self::seconds(60 * 60, 24 * 60 * 60);
    /// Made again after a day, shown for a week at most.
    pub const DAYS: Self = Self::seconds(24 * 60 * 60, 7 * 24 * 60 * 60);
    /// Made again after a week, shown for 30 days at most.
    pub const WEEKS: Self = Self::seconds(7 * 24 * 60 * 60, 30 * 24 * 60 * 60);
    /// Made again after 30 days, shown for a year at most.
    pub const MAX: Self = Self::seconds(30 * 24 * 60 * 60, 365 * 24 * 60 * 60);

    const fn seconds(revalidate: u64, expire: u64) -> Self {
        Self::profile(Duration::from_secs(revalidate), Duration::from_secs(expire))
    }

    /// Like [`new`](Self::new), for a profile of your own, as in Next.js's `cacheLife` in
    /// `next.config.js`:
    ///
    /// ```
    /// use inertia_rsc::CacheLife;
    /// use std::time::Duration;
    ///
    /// const BLOG: CacheLife = CacheLife::profile(Duration::from_secs(60), Duration::from_secs(3600));
    /// ```
    #[must_use]
    pub const fn profile(revalidate: Duration, expire: Duration) -> Self {
        Self {
            revalidate: Some(revalidate),
            expire,
        }
    }

    /// After `revalidate`, the next visitor still gets it, and it is made again in the
    /// background. After `expire`, counted from the same moment, the next visitor waits.
    /// Like the two times of Laravel's `cache::flexible`.
    #[must_use]
    pub fn new(revalidate: impl Into<ExactDuration>, expire: impl Into<ExactDuration>) -> Self {
        Self {
            revalidate: Some(*revalidate.into()),
            expire: *expire.into(),
        }
    }

    fn shortest(self, other: Self) -> Self {
        Self {
            revalidate: self.revalidate.into_iter().chain(other.revalidate).min(),
            expire: self.expire.min(other.expire),
        }
    }
}

macro_rules! until {
    ($($time:ty),*) => {$(
        impl From<$time> for CacheLife {
            fn from(time: $time) -> Self {
                Self { revalidate: None, expire: *ExactDuration::from(time) }
            }
        }
    )*};
}
until!(Span, SignedDuration, Duration, ExactDuration);

/// Gives what the current [`use_cache`](crate::use_cache) function makes a tag, for
/// [`update_tag`] and [`revalidate_tag`]. Like Next.js's `cacheTag`.
///
/// The tag may depend on what was read. When it is updated while the function runs, the
/// result counts as old. For a tag that the function did not have the last time, that is
/// known by the time, so the clocks of an app's servers should agree.
///
/// # Panics
///
/// Panics outside such a function. A [`stored_page`](crate::stored_page) is one too.
#[track_caller]
pub fn cache_tag(tag: impl Into<String>) {
    let scope = Scope::current("cache_tag");
    lock(&scope).name(tag.into());
}

/// Sets how long the result of the current [`use_cache`](crate::use_cache) function lives,
/// like Next.js's `cacheLife`: `cache_life(CacheLife::HOURS)` or `cache_life(10.minutes())`.
///
/// Without it, that is [`CacheLife::DEFAULT`], or shorter when something cached that the
/// function uses lives shorter.
///
/// # Panics
///
/// Panics outside such a function.
#[track_caller]
pub fn cache_life(life: impl Into<CacheLife>) {
    let scope = Scope::current("cache_life");
    lock(&scope).life = Some(life.into());
}

/// Expires all data with this tag, so that the next visitor waits for new data. Call it in
/// an action, after the change: the page that is refreshed then shows the change.
///
/// Call it after a database transaction, not inside it. Otherwise another visitor may put
/// the old data back before the change is committed.
///
/// [`once_per_request`](crate::once_per_request) functions read again after it, so an action
/// sees its own change.
///
/// # Errors
///
/// Fails when the cache cannot be written.
pub async fn update_tag(tag: &str) -> Result<()> {
    cache::put(&stamp_key(tag, "updated"), stamp(), STAMP_LIFE).await?;
    crate::once::forget().await;
    crate::cdn::expired(tag).await;
    Ok(())
}

/// Has all data with this tag made again, without anyone waiting: the next visitor still
/// gets the old data, and the new data is made in the background meanwhile. For what may
/// be a little late, such as a list of favourites.
///
/// Call it after a database transaction, not inside it, as with [`update_tag`].
///
/// # Errors
///
/// Fails when the cache cannot be written.
pub async fn revalidate_tag(tag: &str) -> Result<()> {
    cache::put(&stamp_key(tag, "revalidated"), stamp(), STAMP_LIFE).await?;
    crate::cdn::expired(tag).await;
    Ok(())
}

tokio::task_local! {
    /// What is being made for the cache in this task.
    static SCOPE: Arc<Mutex<Scope>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Making {
    /// The result of a cached function.
    Result,
    /// A page that will be stored.
    Page,
    /// Such a page, but for this visitor only: tags and times are of no use.
    ForThisVisit,
}

/// What this code is a part of, if that is known.
pub(crate) fn making() -> Option<Making> {
    SCOPE.try_with(|scope| lock(scope).kind).ok()
}

/// `work`, in which `cache_tag` and `cache_life` do nothing unless a page is being stored.
pub(crate) async fn page_scope<F: Future>(work: F) -> F::Output {
    if making().is_some() {
        return work.await;
    }
    let scope = Scope::new(Making::ForThisVisit, Stamps::new(), None);
    SCOPE.scope(Arc::new(Mutex::new(scope)), work).await
}

/// `work` for a task of its own, which is still a part of what this code is a part of.
pub(crate) fn carry<F: Future>(work: F) -> impl Future<Output = F::Output> {
    let scope = SCOPE.try_with(Clone::clone).ok();
    async move {
        match scope {
            Some(scope) => SCOPE.scope(scope, work).await,
            None => work.await,
        }
    }
}

/// What is being made is not for the next visitor.
pub(crate) fn do_not_keep() {
    let _ = SCOPE.try_with(|scope| lock(scope).personal = true);
}

/// What is known so far about something that is being made.
struct Scope {
    kind: Making,
    /// When that started, in microseconds.
    started: i64,
    /// The stamps from before it was started, also of tags that it may not get.
    before: Stamps,
    /// `None`: named by `cache_tag`, and not known before.
    tags: BTreeMap<String, Option<Stamp>>,
    life: Option<CacheLife>,
    /// The shortest life of what was used.
    used: CacheLife,
    /// Something in it belongs to one request, so it is not kept.
    personal: bool,
    /// What `#[once_per_request]` functions have read for it, apart from the request's.
    store: Store,
}

impl Scope {
    fn new(kind: Making, before: Stamps, life: Option<CacheLife>) -> Self {
        Self {
            kind,
            started: now(),
            before,
            tags: BTreeMap::new(),
            life,
            used: CacheLife::DEFAULT,
            personal: false,
            store: Store::default(),
        }
    }

    #[track_caller]
    fn current(function: &str) -> Arc<Mutex<Self>> {
        SCOPE.try_with(Clone::clone).unwrap_or_else(|_| {
            panic!("`{function}` can only be called in a `#[use_cache]` function, in the closure of `cached`, or in the handler of a `#[stored_page]`")
        })
    }

    fn name(&mut self, tag: String) {
        let before = self.before.get(&tag).cloned();
        self.tags.entry(tag).or_insert(before);
    }

    /// Something cached was used: what is made with it is as old, and expires with it.
    fn uses(&mut self, tags: &Stamps, life: CacheLife) {
        for (tag, stamp) in tags {
            self.name(tag.clone());
            let started = self.started;
            // Two moments, so one of them is old. No stamp is ever empty. What was read
            // before this may be older too, if the tag has changed since the start.
            let settle = |known: Option<&String>, stamp: &String| match known {
                Some(known) if known != stamp => String::new(),
                None if time_of(stamp) >= started => String::new(),
                _ => stamp.clone(),
            };
            if let Some(known) = self.tags.get_mut(tag) {
                *known = Some(Stamp {
                    updated: settle(known.as_ref().map(|known| &known.updated), &stamp.updated),
                    revalidated: settle(
                        known.as_ref().map(|known| &known.revalidated),
                        &stamp.revalidated,
                    ),
                });
            }
        }
        self.used = self.used.shortest(life);
    }
}

/// Where `#[once_per_request]` keeps values inside something that is being made.
pub(crate) fn store() -> Option<Store> {
    let of = |scope: &Arc<Mutex<Scope>>| {
        let scope = lock(scope);
        (scope.kind != Making::ForThisVisit).then(|| scope.store.clone())
    };
    SCOPE.try_with(of).ok().flatten()
}

fn lock(scope: &Mutex<Scope>) -> MutexGuard<'_, Scope> {
    scope.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where something is kept.
pub(crate) struct Place {
    pub(crate) key: String,
    /// For messages.
    pub(crate) name: String,
    /// Kept with it, and compared, when the key is only a hash of them.
    pub(crate) arguments: String,
    /// Known before it is made.
    pub(crate) tags: Vec<String>,
    pub(crate) life: Option<CacheLife>,
    /// The name of one of Laravel's cache stores, if it is not the default one. The stamps of
    /// tags are always in that one.
    pub(crate) store: Option<&'static str>,
    pub(crate) of: Of,
}

/// Who may get it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Of {
    Everyone,
    /// The visitor is in the key.
    OneVisitor,
    /// The same for everyone, and a page.
    EveryoneAsAPage,
}

impl Place {
    async fn get(&self) -> Result<Option<Value>> {
        match self.store {
            Some(store) => cache::store(store)?.get(&self.key).await,
            None => cache::get(&self.key).await,
        }
    }

    async fn put(&self, entry: &Entry, life: Duration) -> Result<()> {
        match self.store {
            Some(store) => cache::store(store)?.put(&self.key, entry, life).await,
            None => cache::put(&self.key, entry, life).await,
        }
    }
}

/// What the cache can hold: data, and [`Node`](crate::Node).
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be cached",
    note = "what a cached function returns is a `Node`, or implements `Serialize` and `Deserialize`"
)]
pub trait CacheValue: Sized + Send + 'static {
    /// Waits for the parts that are still being made.
    fn settle(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(std::future::ready(Ok(())))
    }
    fn write(&self) -> Result<String>;
    fn read(text: &str) -> Option<Self>;
}

impl<T: Serialize + DeserializeOwned + Send + 'static> CacheValue for T {
    fn write(&self) -> Result<String> {
        Ok(serde_json::to_string(self)?)
    }
    fn read(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }
}

/// The two stamps of each tag.
type Stamps = BTreeMap<String, Stamp>;

#[derive(Clone, Serialize, Deserialize)]
struct Stamp {
    updated: String,
    revalidated: String,
}

/// What is in the cache under the key.
#[derive(Serialize, Deserialize)]
struct Entry {
    /// As text, so that whatever is wrong with it, the entry can be read.
    value: String,
    arguments: String,
    tags: Stamps,
    /// In microseconds.
    made: i64,
    revalidate: Option<Duration>,
    expire: Duration,
}

struct Found<T> {
    value: T,
    fresh: bool,
    age: Duration,
    tags: Stamps,
    life: CacheLife,
}

fn now() -> i64 {
    laravel::now().timestamp().as_microsecond()
}

fn stamp_key(tag: &str, kind: &str) -> String {
    format!("inertia-rsc:tag:{}:{kind}", short(tag))
}

/// A long name by its hash: a database has room for 255 characters. Two names with the
/// same hash would only have data made again more often.
fn short(name: &str) -> String {
    if name.len() <= 100 {
        return name.to_owned();
    }
    let mut hasher = DefaultHasher::new();
    name.hash(&mut hasher);
    format!("#{:016x}", hasher.finish())
}

/// Never the same twice. A counter could start again after the store has dropped it, and
/// make old data valid again. The time is for tags that are named late.
fn stamp() -> String {
    format!("{}:{}", now(), laravel::str::random(20))
}

/// For a tag that has none yet: nothing was updated.
fn first_stamp() -> String {
    format!("0:{}", laravel::str::random(20))
}

fn time_of(stamp: &str) -> i64 {
    let time = stamp.split(':').next().and_then(|time| time.parse().ok());
    time.unwrap_or(i64::MAX)
}

fn stamps_of<'a>(
    tags: impl Iterator<Item = &'a String>,
    mut values: impl Iterator<Item = Option<Value>>,
) -> Stamps {
    // A tag without a stamp gets one here, which `keep` stores.
    let mut next = || match values.next().flatten() {
        Some(Value::String(stamp)) => stamp,
        _ => first_stamp(),
    };
    tags.map(|tag| {
        let (updated, revalidated) = (next(), next());
        (
            tag.clone(),
            Stamp {
                updated,
                revalidated,
            },
        )
    })
    .collect()
}

fn stamp_keys<'a>(tags: impl Iterator<Item = &'a String>) -> Vec<String> {
    tags.flat_map(|tag| [stamp_key(tag, "updated"), stamp_key(tag, "revalidated")])
        .collect()
}

/// The data, if it may still be shown, and the current stamps of the tags that it had, and
/// of those that are known before. One request to the store, and another if the data has more tags.
async fn look<T: CacheValue>(place: &Place) -> Result<(Option<Found<T>>, Stamps)> {
    let mut keys = stamp_keys(place.tags.iter());
    let (entry, values) = if place.store.is_some() {
        let values = async {
            if keys.is_empty() {
                return Ok(Vec::new());
            }
            cache::many::<Value>(&keys).await
        };
        let (entry, values) = futures_util::future::try_join(place.get(), values).await?;
        (entry, values.into_iter())
    } else {
        keys.insert(0, place.key.clone());
        let mut values = cache::many::<Value>(&keys).await?.into_iter();
        (values.next().flatten(), values)
    };
    let mut stamps = stamps_of(place.tags.iter(), values);

    // Data that an older version of the app has stored may have another shape.
    let entry = entry.and_then(|entry| serde_json::from_value::<Entry>(entry).ok());
    let Some(entry) = entry.filter(|entry| {
        entry.arguments == place.arguments
            && place.tags.iter().all(|tag| entry.tags.contains_key(tag))
    }) else {
        return Ok((None, stamps));
    };
    let more: Vec<String> = entry
        .tags
        .keys()
        .filter(|tag| !stamps.contains_key(*tag))
        .cloned()
        .collect();
    if !more.is_empty() {
        let keys = stamp_keys(more.iter());
        let values = cache::many::<Value>(&keys).await?;
        stamps.extend(stamps_of(more.iter(), values.into_iter()));
    }
    let same = |part: fn(&Stamp) -> &String| {
        let mut tags = entry.tags.iter();
        tags.all(|(tag, stamp)| stamps.get(tag).map(part) == Some(part(stamp)))
    };
    if !same(|stamp| &stamp.updated) {
        return Ok((None, stamps));
    }
    let age = Duration::from_micros(u64::try_from(now() - entry.made).unwrap_or(0));
    let late = entry.revalidate.is_some_and(|time| age >= time);
    let fresh = !late && same(|stamp| &stamp.revalidated);
    let life = CacheLife {
        revalidate: entry.revalidate,
        expire: entry.expire,
    };
    let found = T::read(&entry.value).map(|value| Found {
        value,
        fresh,
        age,
        tags: entry.tags,
        life,
    });
    Ok((found, stamps))
}

pub(crate) async fn find_or_make<T, F, Fut>(place: Place, make: F) -> Result<T>
where
    T: CacheValue,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = Result<T>> + Send + 'static,
{
    Ok(find_or_make_until(place, make).await?.0)
}

/// How long something can be kept elsewhere: until it is made again, and how long after that
/// it may still be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Left {
    pub(crate) fresh: Duration,
    pub(crate) stale: Duration,
    /// Of all that is in it.
    pub(crate) tags: Vec<String>,
}

impl Left {
    fn new(life: CacheLife, age: Duration, fresh: bool, tags: &Stamps) -> Self {
        let expire = life.expire.saturating_sub(age);
        let until = life.revalidate.unwrap_or(life.expire).min(life.expire);
        let left = if fresh {
            until.saturating_sub(age)
        } else {
            Duration::ZERO // A newer one is being made.
        };
        Self {
            fresh: left,
            stale: expire.saturating_sub(left),
            tags: tags.keys().cloned().collect(),
        }
    }
}

/// Also how long it can be kept elsewhere. `None`: it was not kept here either.
pub(crate) async fn find_or_make_until<T, F, Fut>(
    place: Place,
    make: F,
) -> Result<(T, Option<Left>)>
where
    T: CacheValue,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = Result<T>> + Send + 'static,
{
    let around = SCOPE.try_with(Clone::clone).ok();
    let around = around.filter(|scope| lock(scope).kind != Making::ForThisVisit);
    // As in Next.js, nothing is kept or read then.
    if crate::draft::is_on().await {
        let made = make_and_keep(&place, None, make).await?;
        if let Some(around) = around {
            lock(&around).personal = true;
        }
        return Ok((made.value, None));
    }
    let (found, stamps) = look::<T>(&place).await?;
    let left;
    let made = match found {
        // Old data inside something that is made now would make that old at once.
        Some(found) if found.fresh || around.is_none() => {
            left = Some(Left::new(found.life, found.age, found.fresh, &found.tags));
            if !found.fresh {
                // This only fails while the server stops. The next visitor tries again.
                let _ = laravel::task::background(make_again(place, make));
            }
            Made {
                value: found.value,
                tags: found.tags,
                life: found.life,
                personal: false,
            }
        }
        _ => {
            let made = make_and_keep(&place, Some(stamps), make).await?;
            left = (!made.personal).then(|| Left::new(made.life, Duration::ZERO, true, &made.tags));
            made
        }
    };
    if let Some(around) = around {
        let mut around = lock(&around);
        around.uses(&made.tags, made.life);
        around.personal |= made.personal;
    }
    Ok((made.value, left))
}

struct Made<T> {
    value: T,
    tags: Stamps,
    life: CacheLife,
    personal: bool,
}

async fn make_again<T, F, Fut>(place: Place, make: F) -> Result<()>
where
    T: CacheValue,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = Result<T>> + Send + 'static,
{
    let name = format!("inertia-rsc:cached:{}", short(&place.key));
    cache::lock(&name, LOCK_LIFE)?
        .get(|| async {
            let (found, stamps) = look::<T>(&place).await?;
            if !found.is_some_and(|found| found.fresh) {
                make_and_keep(&place, Some(stamps), make).await?;
            }
            Ok(())
        })
        .await?;
    Ok(())
}

/// Makes it without looking for it or keeping it.
pub(crate) async fn only_make<T, F, Fut>(place: &Place, make: F) -> Result<T>
where
    T: CacheValue,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = Result<T>> + Send + 'static,
{
    Ok(make_and_keep(place, None, make).await?.value)
}

/// `stamps` are from before `make`. If a tag changes meanwhile, this data is too old. Without
/// them, it is not kept.
async fn make_and_keep<T, F, Fut>(place: &Place, stamps: Option<Stamps>, make: F) -> Result<Made<T>>
where
    T: CacheValue,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = Result<T>> + Send + 'static,
{
    let keeps = stamps.is_some();
    let kind = match place.of {
        Of::EveryoneAsAPage => Making::Page,
        _ => Making::Result,
    };
    let mut scope = Scope::new(kind, stamps.unwrap_or_default(), place.life);
    let started = scope.started;
    for tag in &place.tags {
        scope.name(tag.clone());
    }
    let scope = Arc::new(Mutex::new(scope));
    let value = SCOPE
        .scope(scope.clone(), async {
            let mut value = make().await?;
            value.settle().await?;
            Ok::<_, laravel::Error>(value)
        })
        .await?;
    let (tags, life, mut personal) = {
        let mut scope = lock(&scope);
        let life = scope.life.unwrap_or(scope.used);
        (std::mem::take(&mut scope.tags), life, scope.personal)
    };
    if !keeps {
        return Ok(Made {
            value,
            tags: Stamps::new(),
            life,
            personal: true,
        });
    }
    let tags = with_late_stamps(tags, started).await?;
    let text = value.write()?;
    if place.of != Of::OneVisitor && !personal {
        refuse_secrets(&text)?;
    }
    let known = format!("{}{}", place.key, place.arguments);
    if let Some(what) = of_the_request(&text, &known, place.of) {
        personal = true;
        warn(place, &what);
    }
    if !personal {
        keep(place, text, &tags, life).await?;
    }
    Ok(Made {
        value,
        tags,
        life,
        personal,
    })
}

/// Tags that were not known before have no stamp from then. One that was changed since then
/// may have changed before the data was read, or after it, so the data counts as old.
async fn with_late_stamps(tags: BTreeMap<String, Option<Stamp>>, started: i64) -> Result<Stamps> {
    let late: Vec<String> = tags
        .iter()
        .filter(|(_, stamp)| stamp.is_none())
        .map(|(tag, _)| tag.clone())
        .collect();
    let mut stamps: Stamps = tags
        .into_iter()
        .filter_map(|(tag, stamp)| Some((tag, stamp?)))
        .collect();
    if late.is_empty() {
        return Ok(stamps);
    }
    let keys = stamp_keys(late.iter());
    let values = cache::many::<Value>(&keys).await?;
    let mut late = stamps_of(late.iter(), values.into_iter());
    for stamp in late.values_mut() {
        for part in [&mut stamp.updated, &mut stamp.revalidated] {
            if time_of(part) >= started {
                part.clear();
            }
        }
    }
    stamps.extend(late);
    Ok(stamps)
}

/// Stores the data, and the stamps that its tags did not have yet. Not before the data was
/// made: a visitor who asks for what does not exist leaves nothing behind. If a tag has got
/// another stamp meanwhile, that one stays, and this data is too old.
async fn keep(place: &Place, value: String, tags: &Stamps, life: CacheLife) -> Result<()> {
    let entry = Entry {
        value,
        arguments: place.arguments.clone(),
        tags: tags.clone(),
        made: now(),
        revalidate: life.revalidate,
        expire: life.expire,
    };
    for (tag, stamp) in tags {
        for (kind, stamp) in [
            ("updated", &stamp.updated),
            ("revalidated", &stamp.revalidated),
        ] {
            if time_of(stamp) == 0 {
                cache::add(&stamp_key(tag, kind), stamp, STAMP_LIFE).await?;
            }
        }
    }
    place.put(&entry, life.expire).await
}

/// The CSRF token is of one visitor, and can be had without an argument that shows it.
fn refuse_secrets(value: &str) -> Result<()> {
    let Ok(token) = laravel::session::csrf_token() else {
        return Ok(());
    };
    if !token.is_empty() && value.contains(&token) {
        return Err(laravel::Error::msg(
            "the CSRF token of one visitor cannot be cached for all: write it outside the cached function, or pass it in as `children`",
        ));
    }
    Ok(())
}

/// Shorter texts are in many results by chance.
const LONG_ENOUGH: usize = 8;

/// What in this result came from the request, and not from an argument or the key. Laravel gives these to
/// any code, so a result that has one may be of one visitor. Only what can be read as a
/// text is found, and nothing from `add_hidden`, which cannot be listed.
fn of_the_request(result: &str, passed_in: &str, of: Of) -> Option<String> {
    let found = |text: &str| {
        let written = serde_json::to_string(text).unwrap_or_default();
        let written = written.trim_matches('"');
        text.chars().count() >= LONG_ENOUGH
            && (result.contains(text) || result.contains(written))
            && !passed_in.contains(text)
            && !passed_in.contains(written)
    };
    if laravel::view::csp_nonce().is_some_and(|nonce| found(&nonce)) {
        return Some("the CSP nonce".to_owned());
    }
    if of == Of::OneVisitor {
        return None;
    }
    let values = laravel::context::all();
    let (name, _) = values.iter().find(|(_, value)| any_text(value, &found))?;
    Some(format!("`{name}` from `laravel::context`"))
}

fn any_text(value: &Value, found: &impl Fn(&str) -> bool) -> bool {
    match value {
        Value::String(text) => found(text),
        Value::Array(items) => items.iter().any(|item| any_text(item, found)),
        Value::Object(fields) => fields.values().any(|field| any_text(field, found)),
        _ => false,
    }
}

/// Once for each function: it is about the code, and not about this visit.
fn warn(place: &Place, what: &str) {
    static WARNED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    let name = &place.name;
    let mut warned = WARNED.lock().unwrap_or_else(PoisonError::into_inner);
    // Keys of `cached` can be many.
    if warned.len() < 1000 && warned.insert(name.clone()) {
        laravel::report(laravel::Error::msg(format!(
            "the result of the cached function {name} has {what} in it, which is of one request. It was not stored: read that outside the function, and pass it in"
        )));
    }
}
