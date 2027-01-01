//! Pages that are the same for everyone, made once and stored: Next.js's static pages, with
//! `revalidate`, `generateStaticParams` and partial prerendering.
//!
//! [`StoredPages`] is the first middleware of the `web` routes. It gives the stored page before
//! a session starts. When there is none, it makes one from a request without anything of the
//! visitor in it, so that nothing of theirs can be in a page that others get.
//!
//! What comes after [`connection`] is left out. The browser shows the page with fallbacks there,
//! and at once asks for the visitor's own page, which has those parts.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::future::Future;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::net::{Ipv4Addr, SocketAddr};
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::task::Poll;

use bytes::Bytes;
use futures_util::future::BoxFuture;
use laravel::axum::body::{to_bytes, Body};
use laravel::axum::extract::{ConnectInfo, FromRequestParts};
use laravel::axum::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use laravel::axum::http::request::Parts;
use laravel::axum::http::{self, Method, StatusCode, Uri};
use laravel::http::{Middleware, Next, Request, Response};
use laravel::{Application, Result};
use laravel_http::http::middleware::TrustProxies;
use serde::{Deserialize, Serialize};

use crate::cache::{self, find_or_make_until, only_make, Left, Making, Of, Place};
use crate::call::{self, VisitAddress};
use crate::consent::Consent;
use crate::draft::draft_mode;
use crate::files::{as_usual, decoded};
use crate::key::key_of;
use crate::middleware::is_crawler;
use crate::{node, node_failures};

/// What `#[stored_page]` registers.
#[doc(hidden)]
pub struct StoredHandler {
    pub module: &'static str,
    pub name: &'static str,
    /// The addresses that are known before anyone asks.
    pub paths: Option<fn() -> Paths>,
    /// A CDN may keep it too.
    pub cdn: bool,
    /// Nothing in it may depend on the visitor.
    pub is_static: bool,
}
type Paths = BoxFuture<'static, Result<Vec<String>>>;
inventory::collect!(StoredHandler);

/// The handlers, by the name that Laravel has for them.
fn handlers() -> &'static HashMap<String, &'static StoredHandler> {
    static HANDLERS: OnceLock<HashMap<String, &'static StoredHandler>> = OnceLock::new();
    HANDLERS.get_or_init(|| {
        let handlers = inventory::iter::<StoredHandler>();
        handlers
            .map(|handler| (format!("{}::{}", handler.module, handler.name), handler))
            .collect()
    })
}

fn handler_of(request: &Request) -> Option<&'static StoredHandler> {
    let route = request.current_route()?;
    handlers().get(route.handler()).copied()
}

/// Then all visits have an address of their own: see cdn.ts.
pub(crate) fn is_any_for_a_cdn() -> bool {
    static ANY: OnceLock<bool> = OnceLock::new();
    *ANY.get_or_init(|| handlers().values().any(|handler| handler.cdn))
}

/// The handler, in which `cache_tag` and `cache_life` work.
#[doc(hidden)]
pub async fn stored_page<F: Future>(handler: F) -> F::Output {
    cache::page_scope(handler).await
}

/// A page that is being made to be stored.
#[derive(Debug)]
pub(crate) struct StoredPage {
    pub(crate) url: String,
    pub(crate) route: Option<String>,
    /// Which parts wait for a visitor.
    waits: Mutex<BTreeSet<&'static str>>,
    is_static: bool,
    /// Something failed. The visitor's own page tells them.
    failed: AtomicBool,
}

impl StoredPage {
    fn new(request: &Request) -> Self {
        Self {
            url: request.uri().path().to_owned(),
            route: request.current_route().map(|route| route.uri().to_owned()),
            waits: Mutex::default(),
            is_static: handler_of(request).is_some_and(|handler| handler.is_static),
            failed: AtomicBool::new(false),
        }
    }

    pub(crate) fn fails(&self) {
        self.failed.store(true, Ordering::Relaxed);
    }

    /// Is there a part that is not in it?
    pub(crate) fn has_gaps(&self) -> bool {
        !self.waits().is_empty() || self.failed.load(Ordering::Relaxed)
    }

    fn waits(&self) -> MutexGuard<'_, BTreeSet<&'static str>> {
        self.waits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What `#[stored_page(static)]` says is not so.
    fn check(&self) -> Result<Option<String>> {
        let parts: Vec<_> = self
            .waits()
            .iter()
            .map(|part| match *part {
                "" => "a `Promise` for a client component".to_owned(),
                part => format!("`{part}`"),
            })
            .collect();
        if !(self.is_static || as_file()) || parts.is_empty() {
            return Ok(None);
        }
        let must_be = if as_file() {
            "is to be a file"
        } else {
            "is `#[stored_page(static)]`"
        };
        let reason = format!(
            "the page {} {must_be}, but {} in it waits for the visitor: `connection()`, or a `#[use_cache(private)]` function, was called",
            self.url,
            parts.join(" and ")
        );
        if refuses(&reason) || laravel::config().app.debug {
            return Err(laravel::Error::msg(reason));
        }
        laravel::report(laravel::Error::msg(reason.clone()));
        Ok(Some(reason))
    }

    /// `work` renders this page.
    pub(crate) async fn rendering<F: Future>(self: &Arc<Self>, work: F) -> F::Output {
        STORED.scope(self.clone(), work).await
    }
}

tokio::task_local! {
    static STORED: Arc<StoredPage>;
    /// Pages are being made before anyone asks.
    static IN_ADVANCE: InAdvance;
    /// Set when this part turns out to wait for a visitor.
    static WAITS: Arc<AtomicBool>;
}

/// `store_pages` or `export_pages` asks for a page.
#[derive(Clone, Default)]
struct InAdvance {
    /// Why the page will not do.
    refused: Arc<Mutex<Option<String>>>,
    /// The page becomes a file, so nothing in it can wait for a visitor or ask this app. This is the path that the
    /// site has on its host: empty, or like `/project`.
    as_file: Option<Arc<str>>,
}

/// Is the page made in advance? Then who asked is told why it will not do.
pub(crate) fn refuses(reason: &str) -> bool {
    let tell = |asked: &InAdvance| {
        *asked.refused.lock().unwrap_or_else(PoisonError::into_inner) = Some(reason.to_owned());
    };
    IN_ADVANCE.try_with(tell).is_ok()
}

/// Will the page be a file on a host without this app?
pub(crate) fn as_file() -> bool {
    files_under().is_some()
}

/// Where the host has the files: empty for its root, or like `/project`.
pub(crate) fn files_under() -> Option<Arc<str>> {
    let under = IN_ADVANCE.try_with(|asked| asked.as_file.clone());
    under.ok().flatten()
}

/// Runs a part of a page, which has this name. `None`: it is not for a page that is being stored.
pub(crate) async fn part<T, E>(
    name: &'static str,
    part: impl Future<Output = std::result::Result<T, E>>,
    report: impl FnOnce(&E, &StoredPage),
) -> Option<std::result::Result<T, E>> {
    let Ok(page) = STORED.try_with(Clone::clone) else {
        return Some(part.await);
    };
    let waits = Arc::new(AtomicBool::new(false));
    let mut part = pin!(WAITS.scope(waits.clone(), part));
    let result = std::future::poll_fn(|cx| match part.as_mut().poll(cx) {
        Poll::Pending if waits.load(Ordering::Relaxed) => Poll::Ready(None),
        poll => poll.map(Some),
    });
    match result.await {
        None => {
            page.waits().insert(crate::render::name_of(name));
            None
        }
        Some(Err(error)) => {
            report(&error, &page);
            page.fails();
            None
        }
        done => done,
    }
}

/// What comes after this is for one visitor, as with Next.js's `connection()`:
///
/// ```ignore
/// async fn Greeting() -> laravel::Result<Node> {
///     let visitor = connection().await;
///     let session = visitor.extract::<Session>().await?;
///     let name = session.get::<String>("name").unwrap_or_default();
///     Ok(<p>Welcome back, {name}</p>)
/// }
/// ```
///
/// A [`stored_page`](macro@crate::stored_page) has the fallback of the `<Suspense>` around such a
/// component, and the component itself follows for each visitor. Anywhere else this does nothing.
///
/// Next.js finds out by itself that a component reads cookies or a session. Rust cannot, so
/// **call this first in each part of a stored page that depends on who is asking, or on the
/// moment**. A part that does not call it gets the data of a guest, and never that of someone else.
///
/// # Panics
///
/// Panics in a stored page outside `<Suspense>`, because then there is nothing to show in its
/// place, and in a [`use_cache`](crate::use_cache) function, whose result is for everyone.
pub async fn connection() -> Connection {
    let making = cache::making();
    assert!(
        making != Some(Making::Result),
        "`connection()`, or a `#[use_cache(private)]` function, was called in something that is cached for everyone"
    );
    if WAITS
        .try_with(|waits| waits.store(true, Ordering::Relaxed))
        .is_ok()
    {
        std::future::pending::<()>().await;
    }
    assert!(
        making != Some(Making::Page),
        "`connection()`, or a `#[use_cache(private)]` function, was called outside `<Suspense>` in a stored page, so there is nothing to show until the visitor is known: put a `<Suspense>` around that component"
    );
    Connection(Current::of_the_request().await.get())
}

/// The visitor's request, from [`connection`].
#[derive(Debug, Clone)]
pub struct Connection(Option<Arc<Parts>>);

impl Connection {
    /// Anything a Laravel handler can take as an argument, other than the body, as Next.js's
    /// `cookies()` and `headers()`: `connection().await.extract::<Session>().await?`.
    ///
    /// The headers may have been sent, so what a component changes in a session or in cookies
    /// may be lost.
    ///
    /// # Errors
    ///
    /// Fails where the handler would not have been called, for example for a guest, and outside
    /// a request.
    pub async fn extract<T>(&self) -> Result<T>
    where
        T: FromRequestParts<()>,
        T::Rejection: Into<laravel::Error>,
    {
        let Some(parts) = &self.0 else {
            return Err(laravel::Error::msg(
                "there is no visitor here: this does not run for a page",
            ));
        };
        let mut parts = Parts::clone(parts);
        T::from_request_parts(&mut parts, &())
            .await
            .map_err(Into::into)
    }
}

/// The request that a page is being made for.
#[derive(Debug, Clone, Default)]
pub(crate) struct Current(Arc<Mutex<Option<Arc<Parts>>>>);

impl Current {
    pub(crate) async fn of_the_request() -> Self {
        laravel::once(|| async { Self::default() }).await
    }

    pub(crate) fn set(&self, parts: Parts) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(parts));
    }

    fn get(&self) -> Option<Arc<Parts>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Has the stored pages at this address made again, like Next.js's `revalidatePath`. The next
/// visitor waits for the new one. Call it in an action, after the change.
///
/// `path` is an address, such as `/photos/1`, or a route as it is registered, such as
/// `/photos/{photo}`, for all of its pages.
///
/// A stored page already expires with the tags of what is cached in it, so
/// [`update_tag`](crate::update_tag) is usually what you need. This does not reach those functions.
///
/// # Errors
///
/// Fails when the cache cannot be written.
pub async fn revalidate_path(path: &str) -> Result<()> {
    crate::update_tag(&path_tag(path)).await
}

fn path_tag(path: &str) -> String {
    // `/names/é` is `/names/%C3%A9` in a request.
    let path = decoded(path).unwrap_or_else(|| path.to_owned());
    let path = path.trim_matches('/');
    format!("inertia-rsc:path:/{path}")
}

/// The first middleware of the `web` routes.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct StoredPages;

/// The browser asks for the visitor's own page, after a stored one.
const OWN: &str = "x-rsc-own";
/// How it was answered: `hit` or `made`.
const STORED_HEADER: &str = "x-rsc-stored";

impl Middleware for StoredPages {
    async fn handle(&self, request: Request, next: Next) -> Result<Response> {
        let secure = request.is_secure();
        let draft = draft_mode().await;
        draft.read(request.headers());
        let place = if draft.is_enabled() {
            None
        } else {
            place(&request)?
        };
        let cdn = handler_of(&request).is_some_and(|handler| handler.cdn);
        let own_address = cdn && has_its_own_address(&request) && is_for_the_site();
        let (mut response, left) = match place {
            Some(place) => serve(place, request, next).await?,
            None => (next.run(request).await, None),
        };
        draft.write(&mut response, secure)?;
        if cdn {
            tell_the_cdn(response.headers_mut(), left.filter(|_| own_address));
        }
        Ok(response)
    }
}

/// The document has the address of the page, and a visit one with Inertia's version in it.
/// At any other, a CDN that ignores `Vary` would give someone the wrong one of the two.
fn has_its_own_address(request: &Request) -> bool {
    let headers = request.headers();
    let address = request.extension::<VisitAddress>();
    if !headers.contains_key("x-inertia") {
        return address.is_none();
    }
    let version = headers.get("x-inertia-version");
    let version = version.map_or(&b""[..], HeaderValue::as_bytes);
    address.is_some_and(|address| address.0.as_bytes() == version)
}

/// Is it asked for at `APP_URL`? The links in a page can have the address that the request names,
/// and a CDN may pass on an `X-Forwarded-Host` that anyone has sent, and then keep the page.
fn is_for_the_site() -> bool {
    let origin = |url: &str| {
        let url: Uri = url.parse().ok()?;
        let scheme = url.scheme_str()?.to_ascii_lowercase();
        let port = url.port_u16();
        let port = port.unwrap_or(if scheme == "https" { 443 } else { 80 });
        Some((scheme, url.host()?.to_ascii_lowercase(), port))
    };
    let site = origin(&laravel::config().app.url);
    site.is_some() && site == origin(&laravel::url::to("/"))
}

/// As Next.js does for a static page, and for one that is not.
fn tell_the_cdn(headers: &mut HeaderMap, left: Option<Left>) {
    let left = left.filter(|_| !headers.contains_key(header::SET_COOKIE));
    let tags = left
        .as_ref()
        .and_then(|left| crate::cdn::header(&left.tags));
    if let Some((name, tags)) = tags {
        if let (Ok(name), Ok(tags)) = (HeaderName::try_from(name), tags.parse()) {
            headers.insert(name, tags);
        }
    }
    let control = match left {
        // `max-age` is for browsers, which nobody can tell that the page has changed.
        Some(Left { fresh, stale, .. }) => format!(
            "public, max-age=0, s-maxage={}, stale-while-revalidate={}",
            fresh.as_secs().max(1),
            stale.as_secs()
        ),
        None => "private, no-cache, no-store, max-age=0, must-revalidate".to_owned(),
    };
    if let Ok(control) = control.parse() {
        headers.insert(header::CACHE_CONTROL, control);
    }
    headers.append(
        header::VARY,
        HeaderValue::from_static(
            "X-Inertia, X-Inertia-Version, X-Inertia-Partial-Component, X-Rsc-Own, X-Rsc-Slot, X-Rsc-Stream",
        ),
    );
}

/// Where the page is kept, if a stored one will do for this request.
fn place(request: &Request) -> Result<Option<Place>> {
    let headers = request.headers();
    let own = [
        OWN,
        "x-rsc-stream",
        "x-rsc-slot",
        "x-inertia-partial-component",
        "range",
    ];
    if *request.method() != Method::GET
        || call::is_action(request)
        // A stranger can think of any number of these.
        || request.uri().query().is_some()
        // Nor of these. The page also has the address in it, for every next visitor.
        || as_usual(request.uri().path()) != request.uri().path()
        || own.iter().any(|name| headers.contains_key(*name))
        // It cannot ask for the rest.
        || is_crawler(headers)
    {
        return Ok(None);
    }
    let (Some(route), Some(_)) = (request.current_route(), handler_of(request)) else {
        return Ok(None);
    };
    let path = request.uri().path();
    // Inertia answers another version with "load the document again", which is not kept.
    let version = headers
        .get("x-inertia-version")
        .and_then(|version| version.to_str().ok());
    let form = headers
        .contains_key("x-inertia")
        .then(|| version.unwrap_or_default());
    let scripts = std::fs::metadata(laravel::config().app.public_path("build/manifest.json"));
    let scripts = scripts.and_then(|file| file.modified()).ok();
    let scripts = scripts.and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok());
    let site = laravel::url::to("/");
    let arguments = key_of(&(
        site,
        // A middleware before this one may have chosen it.
        laravel::lang::locale(),
        path,
        form,
        scripts.map(|time| time.as_nanos().to_string()),
    ))?;
    let mut hasher = DefaultHasher::new();
    (crate::use_cache::build(), &arguments).hash(&mut hasher);
    Ok(Some(Place {
        key: format!("inertia-rsc:page:{:016x}", hasher.finish()),
        name: route.handler().to_owned(),
        arguments,
        tags: vec![path_tag(path), path_tag(route.uri())],
        life: None,
        store: None,
        of: Of::EveryoneAsAPage,
    }))
}

/// A response that can be kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Kept {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
    /// Every visitor sees all of it as it is.
    whole: bool,
    /// Stands for the CSP nonce, which is another one for each response. Nobody can know it, or
    /// text of a visitor could become the nonce.
    nonce: Option<String>,
    /// Why it is not the static page that its handler says. A visitor's request may have made it.
    #[serde(default)]
    not_static: Option<String>,
}

/// The page, and how long a CDN may keep it.
async fn serve(place: Place, request: Request, next: Next) -> Result<(Response, Option<Left>)> {
    let made = Arc::new(AtomicBool::new(false));
    let seen = made.clone();
    let make = move || async move {
        seen.store(true, Ordering::Relaxed);
        make(request, next).await
    };
    // The scripts change all the time while Vite's dev server runs. And a page for a file is another one.
    let keeps = laravel::view::vite_react_refresh().as_str().is_empty() && !as_file();
    let (kept, left) = if keeps {
        find_or_make_until(place, make).await?
    } else {
        (only_make(&place, make).await?, None)
    };
    if let Some(reason) = kept.not_static.as_ref().filter(|reason| refuses(reason)) {
        return Err(laravel::Error::msg(reason.clone()));
    }
    let how = if made.load(Ordering::Relaxed) {
        "made"
    } else {
        "hit"
    };
    // A nonce is for one response only. As in Next.js, a page with a gap is not static.
    let left = left.filter(|_| kept.whole && kept.nonce.is_none());
    Ok((kept.into_response(how)?, left))
}

/// Asks the app for the page, as a guest.
async fn make(request: Request, next: Next) -> Result<Kept> {
    let page = Arc::new(StoredPage::new(&request));
    let mut request = request.into_http();
    *request.body_mut() = Body::empty();
    let headers = request.headers_mut();
    *headers = impersonal(headers);
    by_nobody(&mut request);
    // As a browser asks for it, whatever `store_pages` and HTTP/2 have in the address.
    let uri = request.uri().clone();
    if let (Some(scheme), Some(host)) = (uri.scheme_str(), uri.authority()) {
        let (scheme, host) = (scheme.parse()?, host.as_str().parse()?);
        let headers = request.headers_mut();
        headers.entry("x-forwarded-proto").or_insert(scheme);
        headers.entry(header::HOST).or_insert(host);
        *request.uri_mut() = uri
            .path_and_query()
            .map_or("/", |path| path.as_str())
            .parse()?;
    }
    request.extensions_mut().insert(page.clone());
    let response = next.run(Request::from_http(request)).await;

    let not_static = page.check()?;
    let (parts, body) = response.into_http().into_parts();
    let body = String::from_utf8(to_bytes(body, usize::MAX).await?.into())?;
    let html = parts
        .headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"text/html"));
    // Without Node the page is made in the browser. The next visitor may have more luck.
    let without_node = html && !body.contains(crate::node::STORED) && laravel::config().inertia.ssr;
    let failed = page.failed.load(Ordering::Relaxed);
    if parts.status != StatusCode::OK || failed || without_node {
        cache::do_not_keep();
    }
    if failed && as_file() {
        // The reason has been reported.
        refuses(&format!(
            "the page {} was not written: a part of it failed",
            page.url
        ));
    }
    let nonce = laravel::view::csp_nonce().filter(|nonce| !nonce.is_empty());
    let place = laravel::str::random(32);
    let hide = |text: &str| match &nonce {
        Some(nonce) => text.replace(nonce.as_str(), &place),
        None => text.to_owned(),
    };
    let headers = parts
        .headers
        .iter()
        .filter(|(name, _)| !of_one_response(name));
    let headers = headers
        .filter_map(|(name, value)| Some((name.as_str().to_owned(), hide(value.to_str().ok()?))));
    let headers: Vec<_> = headers.collect();
    let body = hide(&body.replace(crate::node::STORED, ""));
    let is_there = body.contains(&place) || headers.iter().any(|(_, value)| value.contains(&place));
    Ok(Kept {
        status: parts.status.as_u16(),
        headers,
        body,
        whole: !page.has_gaps(),
        nonce: is_there.then_some(place),
        not_static,
    })
}

/// Takes the visitor's address away: `request.ip()` gives `0.0.0.0`.
fn by_nobody(request: &mut http::Request<Body>) {
    const FROM: &str = "x-forwarded-for";
    let nobody = SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0));
    let extensions = request.extensions_mut();
    extensions.insert(ConnectInfo(nobody));
    extensions.remove::<Consent>();
    // The one that a proxy told has a type which only Laravel can make, so Laravel hears it
    // from a proxy again.
    let headers = request.headers_mut();
    headers.insert(FROM, HeaderValue::from_static("0.0.0.0"));
    TrustProxies::default()
        .on_laravel_cloud(true)
        .apply(request);
    request.headers_mut().remove(FROM);
}

/// Only what does not tell visitors apart. A list of what may stay, because an app can sign
/// someone in by any header.
fn impersonal(headers: &HeaderMap) -> HeaderMap {
    const STAY: [&str; 7] = [
        "host",
        "x-inertia",
        "x-inertia-version",
        "x-forwarded-host",
        "x-forwarded-proto",
        "x-forwarded-port",
        "x-forwarded-prefix",
    ];
    let stay = headers
        .iter()
        .filter(|(name, _)| STAY.contains(&name.as_str()));
    let mut headers: HeaderMap = stay
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    // The first visitor does not choose between a page and JSON for all others.
    headers.insert(
        header::ACCEPT,
        HeaderValue::from_static("text/html, application/xhtml+xml"),
    );
    headers
}

/// The cookies are of a session that nobody has.
fn of_one_response(name: &HeaderName) -> bool {
    [
        header::SET_COOKIE,
        header::CONTENT_LENGTH,
        header::DATE,
        header::TRANSFER_ENCODING,
        header::CONNECTION,
    ]
    .contains(name)
        || name == "x-request-id"
}

impl Kept {
    fn into_response(self, how: &'static str) -> Result<Response> {
        // The middleware that makes one may not have run.
        let nonce = self.nonce.map(|place| {
            let own = laravel::view::csp_nonce().filter(|nonce| !nonce.is_empty());
            let own = own.map_or_else(
                || laravel::str::random(32),
                |nonce| nonce.replace(['"', '<', '&'], ""),
            );
            (place, own)
        });
        let show = |text: String| match &nonce {
            Some((place, own)) => text.replace(place, own),
            None => text,
        };
        let mut response = http::Response::builder().status(self.status);
        for (name, value) in self.headers {
            response = response.header(name, show(value));
        }
        let mut response = response.body(Body::from(show(self.body)))?;
        response
            .headers_mut()
            .insert(STORED_HEADER, HeaderValue::from_static(how));
        Ok(Response::from_http(response))
    }
}

/// Makes the stored pages before anyone asks for them, like `next build`: those whose route has
/// no parameters, and those that `#[stored_page(paths = …)]` names. Returns their addresses.
///
/// Call it in a command that you run on each deploy, with the program that will serve them. The
/// store of the cache must be one that the server also uses, such as `redis` or `database`, and
/// not `memory`. Node must run too.
///
/// ```ignore
/// // `configure()` is what `main` runs.
/// async fn store() -> laravel::Result<()> {
///     let app = configure().create();
///     app.boot().await?;
///     store_pages(&app).await?;
///     Ok(())
/// }
/// ```
///
/// # Errors
///
/// Fails when a page is not a page, for example because its handler fails, or when a function
/// for `paths` fails.
pub async fn store_pages(app: &Application) -> Result<Vec<String>> {
    let (paths, _) = addresses(app).await?;
    let site = Site::of(app, None)?;
    for path in &paths {
        site.page(path).await?;
    }
    Ok(paths)
}

/// The addresses of the pages that can be made in advance, and the routes that do not say theirs.
pub(crate) async fn addresses(app: &Application) -> Result<(Vec<String>, Vec<String>)> {
    let (mut paths, mut unknown) = (Vec::new(), Vec::new());
    for route in app.routes().iter() {
        let Some(handler) = handlers().get(&route.handler) else {
            continue;
        };
        match handler.paths {
            Some(of) => paths.extend(app.scope(async || of().await).await?),
            None if !route.uri.contains('{') => paths.push(route.uri.clone()),
            None => unknown.push(route.uri.clone()), // Each is stored when someone first asks for it.
        }
    }
    // Two routes can have the same handler, which then names all its pages twice.
    let mut seen = HashSet::new();
    paths.retain(|path| seen.insert(path.clone()));
    Ok((paths, unknown))
}

/// The app, asked for pages before a visitor does.
pub(crate) struct Site {
    app: Application,
    router: laravel::axum::Router,
    scheme: String,
    host: String,
    /// As in [`InAdvance`].
    as_file: Option<Arc<str>>,
}

/// What it answered.
pub(crate) type Answered = (http::response::Parts, Bytes);

impl Site {
    pub(crate) fn of(app: &Application, as_file: Option<&str>) -> Result<Self> {
        let site: Uri = app.config().app.url.parse()?;
        let host = site
            .authority()
            .map_or_else(|| "localhost".to_owned(), ToString::to_string);
        Ok(Self {
            app: app.clone(),
            router: app.clone().into_router(),
            scheme: site.scheme_str().unwrap_or("http").to_owned(),
            host,
            as_file: as_file.map(Arc::from),
        })
    }

    /// `version`: for a visit, the one that Inertia wants to hear.
    pub(crate) async fn ask(&self, path: &str, version: Option<HeaderValue>) -> Result<Answered> {
        // The scheme is in the address. No proxy sends this, so Laravel would not believe
        // a header.
        let path = as_usual(path.trim_start_matches('/'));
        let address = format!("{}://{}/{path}", self.scheme, self.host);
        let mut request = http::Request::get(address).header(header::HOST, &self.host);
        if let Some(version) = version {
            request = request
                .header("x-inertia", "true")
                .header("x-inertia-version", version);
        }
        let request = request.body(Body::empty())?;
        let asked = InAdvance {
            as_file: self.as_file.clone(),
            ..InAdvance::default()
        };
        let refused = asked.refused.clone();
        let answer = IN_ADVANCE.scope(asked, call_router(self.router.clone(), request));
        let (response, failure) = if self.as_file.is_some() {
            node_failures::watch(answer).await
        } else {
            (answer.await, None)
        };
        let refused = refused
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(reason) = refused {
            return Err(laravel::Error::msg(reason));
        }
        if let Some(reason) = failure {
            return Err(self.lacks_html(&format!("/{path}"), Some(&reason)).await);
        }
        let (parts, body) = response.into_parts();
        Ok((parts, to_bytes(body, usize::MAX).await?))
    }

    /// The error for a page that Node should have made. `reason`: Inertia's, when it asked Node.
    pub(crate) async fn lacks_html(&self, path: &str, reason: Option<&str>) -> laravel::Error {
        let why = match reason {
            Some(reason) if self.app.scope(node::is_there).await => format!(
                "Node could not make its HTML: {reason}. If the page only works in the browser, give it `without_ssr()`"
            ),
            // Also when one page keeps it so busy that it does not answer.
            _ => format!(
                "Inertia's Node process does not answer, so it has no HTML{}. Build it with `npm run build:ssr` and start it with `npm run ssr`",
                reason.map(|reason| format!(": {reason}")).unwrap_or_default()
            ),
        };
        laravel::Error::msg(format!("the page {path} was not written: {why}"))
    }

    /// A stored page as a document, and as the answer to a visit.
    pub(crate) async fn page(&self, path: &str) -> Result<(Answered, Answered)> {
        let page = self.ask(path, None).await?;
        let (made, status) = (
            if self.as_file.is_some() {
                "written"
            } else {
                "stored"
            },
            page.0.status,
        );
        if status != StatusCode::OK {
            return Err(laravel::Error::msg(format!(
                "the page {path} was not {made}: it has status {status}"
            )));
        }
        if !page.0.headers.contains_key(STORED_HEADER) {
            return Err(laravel::Error::msg(format!(
                "the page {path} was not {made}: `paths` gives addresses without a query"
            )));
        }
        // Inertia tells which version it wants.
        let mut visit = self.ask(path, Some(HeaderValue::from_static("?"))).await?;
        if visit.0.status == StatusCode::CONFLICT {
            if let Some(version) = visit.0.headers.get("x-inertia-version") {
                visit = self.ask(path, Some(version.clone())).await?;
            }
        }
        Ok((page, visit))
    }
}

async fn call_router(
    mut router: laravel::axum::Router,
    request: http::Request<Body>,
) -> http::Response<Body> {
    use laravel::axum::extract::Request as AxumRequest;
    let service =
        <laravel::axum::Router as tower_service::Service<AxumRequest>>::call(&mut router, request);
    service.await.unwrap_or_else(|never| match never {})
}
