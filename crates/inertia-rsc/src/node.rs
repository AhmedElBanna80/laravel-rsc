//! Slow parts as HTML. Inertia's Node process has rendered the page with its
//! fallbacks, and keeps React's stream open. It gets each row as it becomes ready,
//! and gives the HTML that React makes of it.
//!
//! Inertia's own server in Node takes one request and gives one answer, so there are
//! two kinds of requests, to the address that Inertia uses as well: one brings rows,
//! the other waits for HTML. `js/src/server.tsx` answers both. Whatever goes wrong
//! here, the browser has the rows too, and draws the slow parts itself.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, PoisonError, RwLock};
use std::time::Instant;

use futures_util::stream::{self, Stream, StreamExt};
use inertia::ssr::HttpGateway;
use laravel::axum::body::{to_bytes, Body, HttpBody};
use laravel::axum::http::{
    self,
    header::{CONTENT_ENCODING, CONTENT_TYPE},
};
use laravel::http::{client, Response};
use laravel::inertia::Config;
use laravel::time::ToSpan;
use serde::Deserialize;
use serde_json::{json, value::RawValue, Value as Json};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::report::{self, RequestError};

/// A rendered page, as Vite's dev server allows nothing else.
#[derive(Deserialize)]
struct Answer {
    /// Holds [`DONE`] when no more HTML will come.
    head: Vec<String>,
    body: String,
}

const DONE: &str = "done";
/// With [`DONE`], when this process does not know the page, for example because it was started again.
const GONE: &str = "gone";

/// What Node adds to the HTML of a page when it can go on with it.
/// Node leaves it in a page that will be stored: it has rendered this one.
pub(crate) const STORED: &str = "<!--rsc-html:stored-->";

/// Takes the mark for the content `id` out of `html`, and says where Node goes on with it.
pub(crate) fn take_mark(html: &mut String, id: &str) -> Option<Place> {
    let start = format!("<!--rsc-html:{id}");
    let from = html.find(&start)?;
    let rest = &html[from + start.len()..];
    let length = rest.find("-->")?;
    let place = match &rest[..length] {
        "" => Place::Shared,
        port => Place::Own(port.strip_prefix(':')?.parse().ok()?),
    };
    html.replace_range(from..from + start.len() + length + "-->".len(), "");
    // Elsewhere, nobody can go on with it. The browser draws the slow parts.
    (place == Place::Shared || is_here(&base())).then_some(place)
}

/// Which of Node's addresses has the page.
#[derive(Debug, PartialEq)]
pub(crate) enum Place {
    /// The one that Inertia's gateway uses.
    Shared,
    /// One of several processes, at a port of its own on this computer.
    Own(u16),
}

/// The HTML for `rows`, which are JSON, in pieces as React finishes them.
pub(crate) fn html(
    id: String,
    place: &Place,
    rows: UnboundedReceiver<String>,
) -> impl Stream<Item = String> + Send {
    let url = match place {
        Place::Shared => address(),
        Place::Own(port) => format!("http://127.0.0.1:{port}/render"),
    };
    let stopped = Arc::new(AtomicBool::new(false));
    let bring = bring(url.clone(), id.clone(), rows, stopped.clone());
    let fetch = stream::unfold(false, move |done| {
        let (url, id, stopped) = (url.clone(), id.clone(), stopped.clone());
        async move {
            if done || stopped.load(Ordering::Relaxed) {
                return None;
            }
            let answer = ask(&url, json!({ "id": id, "wait": true }), &stopped).await?;
            let says = |word| answer.head.iter().any(|line| line == word);
            if says(GONE) {
                lost(&url, "Node does not know this page", &stopped);
            }
            let done = says(DONE);
            Some((answer.body, done))
        }
    });
    let bring = stream::once(bring).filter_map(|()| async { None });
    stream::select(fetch, bring).filter(|html| std::future::ready(!html.is_empty()))
}

async fn bring(
    url: String,
    id: String,
    mut rows: UnboundedReceiver<String>,
    stopped: Arc<AtomicBool>,
) {
    let mut open = true;
    while open {
        let mut ready = Vec::new();
        open = rows.recv_many(&mut ready, 64).await > 0;
        let ready: Vec<Box<RawValue>> = ready
            .into_iter()
            .filter_map(|row| RawValue::from_string(row).ok())
            .collect();
        let message = json!({ "id": id, "rows": ready, "end": !open });
        if ask(&url, message, &stopped).await.is_none() {
            return;
        }
    }
}

/// When it fails, it sets `stopped`: see [`lost`].
async fn ask(url: &str, message: Json, stopped: &AtomicBool) -> Option<Answer> {
    // The rest makes it look like a page to Inertia's server, for its error messages.
    let page = json!({ "component": "slow parts", "props": {}, "url": "", "$rsc": message });
    // Node answers a request that waits after ten seconds at most.
    let response = client::post(url).timeout(20.seconds()).json(page).await;
    let reason = match response {
        Ok(response) if response.successful() => match response.json() {
            Ok(answer) => return Some(answer),
            Err(error) => error.to_string(),
        },
        Ok(response) => format!("status {}", response.status()),
        Err(error) => error.to_string(),
    };
    lost(url, &reason, stopped);
    None
}

/// Node has made the page just now, so this is not because nobody started it. The browser draws the slow parts.
fn lost(url: &str, reason: &str, stopped: &AtomicBool) {
    if !stopped.swap(true, Ordering::Relaxed) {
        tracing::warn!(
            url,
            reason,
            "Node did not go on with the slow parts of a page"
        );
    }
}

/// Inertia's own, and what [`node_at`] was given last.
static BASE: LazyLock<RwLock<String>> =
    LazyLock::new(|| RwLock::new("http://127.0.0.1:13714".to_owned()));

fn base() -> String {
    BASE.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Inertia's Node process is at another address than `http://127.0.0.1:13714`:
///
/// ```
/// # use laravel::inertia;
/// # struct HandleInertiaRequests;
/// impl inertia::Middleware for HandleInertiaRequests {
///     fn configure(&self, config: inertia::Config) -> inertia::Config {
///         inertia_rsc::node_at(config, "http://10.0.0.5:13714")
///     }
/// }
/// ```
///
/// It takes the place of `config.ssr(…)`: Inertia keeps to itself which address it was given, and this library sends the
/// slow parts of a page there too. Without `INERTIA_SSR=true` it changes nothing. While Vite's dev server runs, that one is
/// asked.
///
/// A Node process on another computer has the bundle there, so nothing looks for `bootstrap/ssr/app.js` on this one. There is
/// one address for the whole app, also when it has several Inertia middlewares.
#[must_use]
pub fn node_at(config: Config, url: impl Into<String>) -> Config {
    let url = url.into().trim_end_matches('/').to_owned();
    let settings = laravel::config();
    if !settings.inertia.ssr {
        return config;
    }
    // This runs for each request.
    if base() != url {
        BASE.write()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_from(&url);
    }
    // As Laravel makes its own.
    let gateway = HttpGateway::new()
        .hot_file(settings.app.public_path("hot"))
        .watch(settings.app.debug);
    let gateway = match bundle(&url) {
        Some(bundle) => gateway.bundle(bundle),
        None => gateway,
    };
    config.ssr(gateway.url(url))
}

/// What Node runs, when that is on this computer. Without this file Inertia does not even ask Node.
fn bundle(base: &str) -> Option<PathBuf> {
    is_here(base).then(|| laravel::config().app.base_path.join("bootstrap/ssr/app.js"))
}

/// Is Node on this computer? The ports of its own that several processes have are only open there.
fn is_here(base: &str) -> bool {
    let host = base.split_once("://").map_or(base, |(_, host)| host);
    ["127.", "localhost", "[::1]"]
        .iter()
        .any(|own| host.starts_with(own))
}

/// Where Inertia's gateway sends pages.
fn address() -> String {
    let hot = laravel::config().app.public_path("hot");
    match std::fs::read_to_string(hot) {
        Ok(server) => format!("{}/__inertia_ssr", server.trim().trim_end_matches('/')),
        Err(_) => format!("{}/render", base()),
    }
}

/// Laravel says once that Node cannot be reached, and nothing when it was never built or is
/// back. Without it a page has no HTML until its scripts have run, which nobody sees who has fast ones.
pub(crate) struct Watch {
    gone: AtomicBool,
    /// When it was last reported, in seconds since `start`.
    told: AtomicU64,
    /// So long after that, a page with HTML means that it works again.
    back: u64,
    /// When it was last asked. Then not again for a while.
    asked: AtomicU64,
    start: LazyLock<Instant>,
}

pub(crate) static WATCH: Watch = Watch::new();
const PAUSE: u64 = 10;
/// A process that is too busy answers now and then. That is one report, and not one for each time.
const BACK: u64 = 60;

impl Watch {
    const fn new() -> Self {
        Self {
            gone: AtomicBool::new(false),
            told: AtomicU64::new(0),
            back: BACK,
            asked: AtomicU64::new(u64::MAX),
            start: LazyLock::new(Instant::now),
        }
    }

    /// After a page that should have HTML: has Node just gone? `is_there` asks it, because a page may
    /// have none for another reason, such as an error in it, which Laravel reports, or `without_ssr()`.
    async fn has_gone(&self, has_html: bool, is_there: impl AsyncFnOnce() -> bool) -> bool {
        let now = self.start.elapsed().as_secs();
        if has_html {
            if now >= self.told.load(Ordering::Relaxed) + self.back {
                self.gone.store(false, Ordering::Relaxed);
            }
            return false;
        }
        let last = self.asked.load(Ordering::Relaxed);
        if self.gone.load(Ordering::Relaxed) || (last != u64::MAX && now < last + PAUSE) {
            return false;
        }
        self.asked.store(now, Ordering::Relaxed);
        let has_gone = !is_there().await && !self.gone.swap(true, Ordering::Relaxed);
        if has_gone {
            self.told.store(now, Ordering::Relaxed);
        }
        has_gone
    }
}

/// Is it a page of Inertia that Node did not make?
pub(crate) fn lacks_html(page: &str) -> bool {
    page.contains("data-page=") && !page.contains("data-server-rendered=\"true\"")
}

pub(crate) async fn is_there() -> bool {
    if bundle(&base()).is_some_and(|bundle| !bundle.exists()) {
        return false;
    }
    // A visitor may wait for this one.
    let answer = client::get(format!("{}/health", base()));
    let answer = answer.timeout(500.milliseconds()).await;
    answer.is_ok_and(|answer| answer.successful())
}

/// Reports it when Node has stopped to make the HTML of first visits.
pub(crate) async fn watch(response: Response, at: &RequestError<'_>) -> laravel::Result<Response> {
    let config = laravel::config();
    // Vite's dev server says itself what is wrong.
    if !config.inertia.ssr || config.app.public_path("hot").exists() {
        return Ok(response);
    }
    let (parts, body) = response.into_http().into_parts();
    let is_html = parts
        .headers
        .get(CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"text/html"));
    // Inertia's page is there as a whole. What a handler streams must not wait for its end here.
    let is_whole = body.size_hint().exact().is_some();
    if !is_html || !is_whole || parts.headers.contains_key(CONTENT_ENCODING) {
        return Ok(Response::from_http(http::Response::from_parts(parts, body)));
    }
    let body = to_bytes(body, usize::MAX).await?;
    let html = std::str::from_utf8(&body).unwrap_or_default();
    if html.contains("data-page=") {
        let has_html = !lacks_html(html);
        if WATCH.has_gone(has_html, is_there).await {
            let error = laravel::Error::msg(format!("Inertia's Node process does not answer at {}, or was not built, so pages have no HTML until their scripts have run. Build it with `npm run build:ssr` and start it with `npm run ssr`. If it is at another address, say so with `inertia_rsc::node_at`.", base()));
            report::tell(&error, at);
            laravel::report(error);
        }
    }
    Ok(Response::from_http(http::Response::from_parts(
        parts,
        Body::from(body),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn node_is_reported_once_each_time_it_goes() {
        let watch = Watch::new();
        assert!(!watch.has_gone(true, async || panic!()).await);
        // This page has no HTML for a reason of its own.
        assert!(!watch.has_gone(false, async || true).await);
        // Not asked for each such page.
        assert!(!watch.has_gone(false, async || panic!()).await);
        watch.asked.store(u64::MAX, Ordering::Relaxed);
        assert!(watch.has_gone(false, async || false).await);
        assert!(!watch.has_gone(false, async || panic!()).await);
        // It is only busy: one page has HTML, and the next has none again.
        assert!(!watch.has_gone(true, async || panic!()).await);
        watch.asked.store(u64::MAX, Ordering::Relaxed);
        assert!(!watch.has_gone(false, async || false).await);
    }

    #[tokio::test]
    async fn node_is_reported_again_when_it_was_back() {
        let mut watch = Watch::new();
        assert!(watch.has_gone(false, async || false).await);
        watch.back = 0;
        watch.asked.store(u64::MAX, Ordering::Relaxed);
        assert!(!watch.has_gone(true, async || panic!()).await);
        assert!(watch.has_gone(false, async || false).await);
    }

    /// Counts the warnings of its thread.
    struct Warnings(Arc<AtomicU64>);

    impl tracing::Subscriber for Warnings {
        fn enabled(&self, about: &tracing::Metadata<'_>) -> bool {
            *about.level() == tracing::Level::WARN && about.target().starts_with("inertia_rsc")
        }
        fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
            tracing::span::Id::from_u64(1)
        }
        fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
        fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
        fn event(&self, _: &tracing::Event<'_>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
        fn enter(&self, _: &tracing::span::Id) {}
        fn exit(&self, _: &tracing::span::Id) {}
    }

    /// How many warnings there are for a page when Node gives this answer to each request.
    async fn warnings_for(answer: &'static str) -> u64 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let node = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = node.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = node.accept().await {
                let _ = socket.read(&mut [0; 4096]).await;
                let _ = socket.write_all(answer.as_bytes()).await;
            }
        });
        let count = Arc::new(AtomicU64::new(0));
        let _heard = tracing::subscriber::set_default(Warnings(count.clone()));
        let (rows, ready) = tokio::sync::mpsc::unbounded_channel();
        rows.send("[]".to_owned()).unwrap();
        drop(rows);
        let html: Vec<String> = html("a".into(), &Place::Own(port), ready).collect().await;
        assert!(html.is_empty(), "{html:?}");
        count.load(Ordering::Relaxed)
    }

    /// The framework's HTTP client works only in an app.
    fn app() -> laravel::testing::prelude::Application {
        laravel::testing::prelude::Application::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .create()
    }

    #[laravel::test(app = app)]
    async fn a_page_without_its_slow_parts_is_in_the_log_once() {
        for answer in [
            "",
            "HTTP/1.1 500 No\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
            "HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nno",
        ] {
            assert_eq!(warnings_for(answer).await, 1, "{answer:?}");
        }
        let whole = "HTTP/1.1 200 OK\r\ncontent-length: 27\r\nconnection: close\r\n\r\n{\"head\":[\"done\"],\"body\":\"\"}";
        assert_eq!(warnings_for(whole).await, 0);
        // Started again between the page and its slow parts.
        let gone = "HTTP/1.1 200 OK\r\ncontent-length: 34\r\nconnection: close\r\n\r\n{\"head\":[\"done\",\"gone\"],\"body\":\"\"}";
        assert_eq!(warnings_for(gone).await, 1);
    }

    #[test]
    fn only_node_on_this_computer_has_ports_of_its_own() {
        for here in [
            "http://127.0.0.1:13714",
            "http://localhost:1",
            "http://[::1]:1",
        ] {
            assert!(is_here(here), "{here}");
        }
        for elsewhere in ["http://10.0.0.5:13714", "http://node:13714"] {
            assert!(!is_here(elsewhere), "{elsewhere}");
        }
    }

    #[test]
    fn the_mark_says_which_process_has_the_page() {
        let take = |html: &str| {
            let mut html = html.to_owned();
            let place = take_mark(&mut html, "ab");
            (html, place)
        };
        assert_eq!(
            take("a<!--rsc-html:ab-->b"),
            ("ab".into(), Some(Place::Shared))
        );
        assert_eq!(
            take("a<!--rsc-html:ab:5123-->b"),
            ("ab".into(), Some(Place::Own(5123)))
        );
        for other in ["<!--rsc-html:abc-->", "<!--rsc-html:ab:99999-->", "ab"] {
            assert_eq!(take(other), (other.into(), None));
        }
    }
}
