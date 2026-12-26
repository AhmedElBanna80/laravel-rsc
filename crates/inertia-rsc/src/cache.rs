//! Tags for Laravel's cache, which has none.
//!
//! Each tag has two stamps in the cache, and cached data keeps the stamps it was made
//! with. Another `updated` stamp than the current one means: too old to show. Another
//! `revalidated` stamp means: show it, and make it again. So changing one stamp reaches
//! all data with the tag, in every store that Laravel has.
use std::collections::BTreeMap;
use std::future::Future;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Duration;

use laravel::cache;
use laravel::time::ZonedDateTimeArithmetic;
use laravel::Result;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
    ttl: impl Into<ZonedDateTimeArithmetic>,
    make: F,
) -> Result<T>
where
    T: Serialize + DeserializeOwned + Send + 'static,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = Result<T>> + Send + 'static,
{
    let tags: Vec<String> = tags
        .into_iter()
        .map(|tag| tag.as_ref().to_owned())
        .collect();
    let ttl = ttl.into();
    let (found, stamps) = look(key, &tags).await?;
    match found {
        Some(Found { value, fresh: true }) => return Ok(value),
        Some(Found {
            value,
            fresh: false,
        }) => {
            let key = key.to_owned();
            // This only fails while the server stops. The next visitor tries again.
            let _ = laravel::task::background(make_again(key, tags, ttl, make));
            return Ok(value);
        }
        None => {}
    }
    // The stamps are from before `make`. If a tag changes meanwhile, this data is too old.
    let value = make().await?;
    keep(key, value, stamps, ttl).await
}

/// Expires all data with this tag, so that the next visitor waits for new data. Call it in
/// an action, after the change: the page that is refreshed then shows the change.
///
/// Call it after a database transaction, not inside it. Otherwise another visitor may put
/// the old data back before the change is committed.
///
/// # Errors
///
/// Fails when the cache cannot be written.
pub async fn update_tag(tag: &str) -> Result<()> {
    cache::put(&stamp_key(tag, "updated"), stamp(), STAMP_LIFE).await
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
    cache::put(&stamp_key(tag, "revalidated"), stamp(), STAMP_LIFE).await
}

/// The two stamps of each tag.
type Stamps = BTreeMap<String, Stamp>;

#[derive(Serialize, Deserialize)]
struct Stamp {
    updated: String,
    revalidated: String,
}

/// What is in the cache under the key.
#[derive(Serialize, Deserialize)]
struct Entry<T> {
    value: T,
    tags: Stamps,
}

struct Found<T> {
    value: T,
    fresh: bool,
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
/// make old data valid again.
fn stamp() -> String {
    laravel::str::random(20)
}

/// The data, if it may still be shown, and the current stamps. One request to the store.
async fn look<T: DeserializeOwned>(
    key: &str,
    tags: &[String],
) -> Result<(Option<Found<T>>, Stamps)> {
    let mut keys = vec![key.to_owned()];
    for tag in tags {
        keys.extend([stamp_key(tag, "updated"), stamp_key(tag, "revalidated")]);
    }
    let mut values = cache::many::<Value>(&keys).await?.into_iter();
    let entry = values.next().flatten();
    let mut now = Stamps::new();
    for tag in tags {
        // A tag without a stamp gets one here, which `keep` stores.
        let mut next = || match values.next().flatten() {
            Some(Value::String(stamp)) => stamp,
            _ => stamp(),
        };
        let (updated, revalidated) = (next(), next());
        now.insert(
            tag.clone(),
            Stamp {
                updated,
                revalidated,
            },
        );
    }
    // Data that an older version of the app has stored may have another shape.
    let entry = entry.and_then(|entry| serde_json::from_value::<Entry<T>>(entry).ok());
    let found = entry.and_then(|Entry { value, tags }| {
        let same = |part: fn(&Stamp) -> &String| {
            tags.len() == now.len()
                && now
                    .iter()
                    .all(|(tag, stamp)| tags.get(tag).map(part) == Some(part(stamp)))
        };
        same(|stamp| &stamp.updated).then(|| Found {
            fresh: same(|stamp| &stamp.revalidated),
            value,
        })
    });
    Ok((found, now))
}

async fn make_again<T, F, Fut>(
    key: String,
    tags: Vec<String>,
    ttl: ZonedDateTimeArithmetic,
    make: F,
) -> Result<()>
where
    T: Serialize + DeserializeOwned + Send + 'static,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = Result<T>> + Send + 'static,
{
    let lock = cache::lock(&format!("inertia-rsc:cached:{}", short(&key)), LOCK_LIFE)?;
    lock.get(|| async {
        let (found, stamps) = look::<T>(&key, &tags).await?;
        if !found.is_some_and(|found| found.fresh) {
            keep(&key, make().await?, stamps, ttl).await?;
        }
        Ok(())
    })
    .await?;
    Ok(())
}

/// Stores the data, and the stamps that its tags did not have yet. Not before the data was
/// made: a visitor who asks for what does not exist leaves nothing behind. If a tag has got
/// another stamp meanwhile, that one stays, and this data is too old.
async fn keep<T: Serialize>(
    key: &str,
    value: T,
    tags: Stamps,
    ttl: ZonedDateTimeArithmetic,
) -> Result<T> {
    let entry = Entry {
        value: serde_json::to_value(&value)?,
        tags,
    };
    for (tag, stamp) in &entry.tags {
        cache::add(&stamp_key(tag, "updated"), &stamp.updated, STAMP_LIFE).await?;
        cache::add(
            &stamp_key(tag, "revalidated"),
            &stamp.revalidated,
            STAMP_LIFE,
        )
        .await?;
    }
    cache::put(key, &entry, ttl).await?;
    Ok(value)
}
