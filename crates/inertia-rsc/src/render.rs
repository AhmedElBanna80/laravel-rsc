use std::collections::BTreeMap;
use std::convert::Infallible;
use std::fmt;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::rust_rsc::{
    panic_message, render_to_string_with, render_with, ElementType, IntoNode, Node, RenderError,
    RenderOptions, Value,
};
use futures_util::{FutureExt, StreamExt};
use laravel::axum::extract::{FromRequestParts, RawPathParams};
use laravel::axum::http::request::Parts;

use crate::actions::RedirectTo;
use crate::middleware::{Kind, Prepared};
use crate::report::{self, ErrorKind, RequestError};
use crate::stored::StoredPage;
use crate::stream::Rows;
use crate::use_cache::{function_of, is_cached, settle_outside};
use crate::{actions, ServerContent, Waited};

/// Renders server components for the current request. Take it as a handler
/// argument.
#[derive(Debug, Clone)]
pub struct Rsc {
    prepared: Option<Arc<Prepared>>,
    /// What the route names in the address, for `useParams`.
    params: BTreeMap<String, String>,
    /// The page may wait as long as it likes.
    waits_on_purpose: bool,
}

impl<S: Send + Sync> FromRequestParts<S> for Rsc {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Infallible> {
        let params = RawPathParams::from_request_parts(parts, state).await;
        let params = params.iter().flat_map(|params| {
            let pairs = params.iter();
            pairs.map(|(name, value)| (name.to_owned(), value.to_owned()))
        });
        Ok(Rsc {
            params: params.collect(),
            prepared: parts.extensions.get().cloned(),
            waits_on_purpose: false,
        })
    }
}

impl Rsc {
    /// The name of the `<Slot>` that this page is opened in, by a `<Link into="…">`, such as
    /// `Some("modal")`. `None` when it is a page of its own, for example because the visitor
    /// has loaded it again.
    pub fn slot(&self) -> Option<&str> {
        self.prepared.as_ref()?.slot_name.as_deref()
    }

    /// `rsc.instant(false).render(…)`: this page waits on purpose for what is slow outside
    /// `<Suspense>`, so do not warn about it. Like `export const instant = false` in Next.js.
    ///
    /// Without it, the browser's console names the components that a page has waited for, while
    /// Vite's dev server runs. A visitor sees the old page during that time. A wait of less than
    /// 50 ms is not reported, nor is one for a [`use_cache`](crate::use_cache) function. In a [`stored_page`](macro@crate::stored_page) nothing is
    /// reported while it is made. What the
    /// handler itself waits for, before it calls `render`, is not seen here: `instant` from
    /// `inertia-rsc/playwright` finds that too.
    #[must_use]
    pub fn instant(mut self, instant: bool) -> Self {
        self.waits_on_purpose = !instant;
        self
    }

    /// Render a server component into a value for an Inertia prop.
    ///
    /// Returns as soon as everything outside `<Suspense>` is ready. The content
    /// of each `<Suspense>` follows when it is ready, while its fallback shows.
    /// Partial reloads, deferred props and requests other than `GET` cannot
    /// stream: for those it waits for everything. So it does for crawlers.
    ///
    /// When an app has an HTTP client of its own for Inertia, the browser makes two
    /// requests for a page with slow parts, and the handler runs for both. The first
    /// one starts the slow work and then cancels it.
    ///
    /// # Errors
    ///
    /// Fails when the middleware is missing, and, where it waits for everything,
    /// when any part fails or panics. Pass the error on with `?`, and Laravel
    /// logs it and shows its error page. A component that returns a
    /// `laravel::Result` keeps the status of its error, so `Err(laravel::abort(404))`
    /// gives a page "not found". A part that fails after the page has
    /// been sent is reported to Laravel with an id. The page shows the nearest
    /// `ErrorBoundary`, or the `errorFallback` of `<Rsc>`, which get the same id
    /// as `error.digest`.
    pub async fn render(&self, node: impl IntoNode) -> laravel::Result<ServerContent> {
        let Some(prepared) = &self.prepared else {
            return Err(RenderFailed::now(
                "`Rsc` needs its middleware: add `inertia_rsc::install!(middleware);` before Inertia's middleware".into(),
            )
            .into());
        };
        // Vite's dev server serves React's development build, which needs the
        // development form of the output. The refresh preamble is only there
        // while that server runs.
        let dev = !laravel::view::vite_react_refresh().as_str().is_empty();
        let number = prepared.number();
        let content = |flight, open: bool| ServerContent {
            version: FORMAT,
            build: prepared.build,
            dev,
            url: prepared.url.clone(),
            params: self.params.clone(),
            flight,
            open: open.then_some(number),
            shell: open && (prepared.kind == Kind::Shell || prepared.stored.is_some()),
            stored: prepared.stored.is_some(),
            id: open.then(|| prepared.id.clone()),
            waited: None,
            cdn: crate::stored::is_any_for_a_cdn(),
            as_file: crate::stored::as_file(),
            files_under: crate::stored::files_under()
                .filter(|under| !under.is_empty())
                .map(|under| under.to_string()),
            nonce: prepared.place_of_nonce(),
        };
        let mut node = node.into_node();
        if prepared.stored.is_some() {
            // It has no fallback to show in place of these, while those of `<Suspense>` may
            // wait for a visitor.
            let settled = async {
                let settled = settle_outside(&mut node).await;
                settled.map_err(|error| error.to_laravel())
            };
            let settled = AssertUnwindSafe(settled).catch_unwind();
            let settled = settled
                .await
                .unwrap_or_else(|panic| Err(RenderFailed::now(panic_message(&*panic)).into()));
            settled.inspect_err(|error| tell(prepared, error, ErrorKind::StoredPage, None))?;
        }
        let complete_page = prepared.kind == Kind::Complete;
        let mut slow = Vec::new();
        if !complete_page && prepared.kind != Kind::Stream {
            find_slow(&node, &mut slow);
        }
        if complete_page || !slow.is_empty() {
            let started = Instant::now();
            // The first HTML too, when a part of the page has nothing to show until it is ready.
            let options = options_for(prepared, dev);
            let flight = complete(node, options).await;
            let flight = flight.inspect_err(|error| tell(prepared, error, ErrorKind::Render, None));
            let mut content = content(flight?, false);
            if dev && !self.waits_on_purpose {
                content.waited = waited(&slow, started.elapsed());
            }
            return Ok(content);
        }

        let about = prepared.clone();
        let options = options_for(prepared, dev).on_error(move |error| {
            let prepared = &about;
            if let Some(page) = &prepared.stored {
                page.fails();
            }
            let (failure, id) = RenderFailed::later(error);
            // Laravel knows which of its own errors are expected outcomes.
            match &error.laravel {
                Some(error) => {
                    if let Some(RedirectTo(url)) = error.downcast_ref() {
                        return Some(format!("REDIRECT-{url}"));
                    }
                    let status = error.status();
                    let error = error.clone().context(failure);
                    tell(prepared, &error, ErrorKind::SlowPart, Some(&id));
                    laravel::report(error);
                    // The page can then say so, as in Next.js.
                    Some(if status.is_client_error() {
                        format!("HTTP-{}-{id}", status.as_u16())
                    } else {
                        id
                    })
                }
                None => {
                    let failure = laravel::Error::from(failure);
                    tell(prepared, &failure, ErrorKind::SlowPart, Some(&id));
                    laravel::report(failure);
                    Some(id)
                }
            }
        });
        let mut rows = render_with(node, options);
        let mut writer = Writer::new();
        if prepared.kind == Kind::Stream {
            prepared.leave(number, Rows::produce(rows, writer));
            // The value is not sent, but it tells the middleware the prop's name.
            return Ok(content(String::new(), true));
        }
        let mut first = String::new();
        if let Some(page) = &prepared.stored {
            let all = page.rendering(async {
                while let Some(row) = rows.next().await {
                    first.push_str(&writer.text(&row));
                }
            });
            all.await;
            return Ok(content(first, page.has_gaps()));
        }
        if prepared.kind == Kind::Crawler {
            while let Some(row) = rows.next().await {
                first.push_str(&writer.text(&row));
            }
            return Ok(content(first, false));
        }
        // Whatever is ready now belongs to the first piece. Of a shell that is all, and
        // dropping the rest stops the work behind it.
        loop {
            match rows.next().now_or_never() {
                Some(Some(row)) => first.push_str(&writer.text(&row)),
                Some(None) => return Ok(content(first, false)),
                None => break,
            }
        }
        if matches!(prepared.kind, Kind::FirstVisit | Kind::Lines) {
            prepared.leave(number, Rows::produce(rows, writer));
        }
        Ok(content(first, true))
    }
}

/// A part that failed in a page that is being stored, and is left out of it.
pub(crate) fn left_out(error: &RenderError, page: &StoredPage) {
    let (failure, id) = RenderFailed::later(error);
    let error = match &error.laravel {
        Some(error) if error.is::<RedirectTo>() => return,
        Some(error) => error.clone().context(failure),
        None => failure.into(),
    };
    let at = RequestError {
        url: &page.url,
        route: page.route.as_deref(),
        kind: ErrorKind::StoredPage,
        action: None,
        digest: Some(&id),
    };
    report::tell(&error, &at);
    laravel::report(error);
}

fn tell(prepared: &Prepared, error: &laravel::Error, kind: ErrorKind, digest: Option<&str>) {
    let at = RequestError {
        url: &prepared.url,
        route: prepared.route.as_deref(),
        kind,
        action: None,
        digest,
    };
    report::tell(error, &at);
}

/// Titles are for the first HTML only. In the browser Inertia puts them in the document, and
/// one of Laravel's would stay there after a visit that replaces the address.
fn options_for(prepared: &Arc<Prepared>, dev: bool) -> RenderOptions {
    // The times of a stored page are of an earlier request.
    let options = RenderOptions::new()
        .dev(dev)
        .timed(dev && prepared.stored.is_none());
    if matches!(
        prepared.kind,
        Kind::FirstVisit | Kind::Crawler | Kind::Stored
    ) {
        let prepared = prepared.clone();
        options.on_client(move |name, element| {
            crate::head::merge(name, element);
            let early = matches!(element.props.get("strategy"), Some(Value::String(when)) if when == "beforeInteractive");
            if name == "Script" && early {
                prepared.expects_nonce();
            }
        })
    } else {
        options
    }
}

/// Something that a page waits for.
#[derive(Debug, PartialEq)]
enum Slow {
    /// An async component, by the name of its type.
    Component(&'static str),
    /// A client component that gets a promise.
    Client(String),
}

/// Finds async components, and client components that get a promise, with no `<Suspense>`
/// around them. Nothing can be shown in their place, so the page waits, as in Next.js.
fn find_slow(node: &Node, slow: &mut Vec<Slow>) {
    match node {
        Node::Lazy(lazy) => slow.push(Slow::Component(lazy.1.name)),
        Node::Element(element) => {
            for child in &element.children {
                find_slow(child, slow);
            }
            for (_, value) in element.props.iter() {
                find_slow_in(value, slow);
            }
        }
        Node::Fragment(nodes) | Node::List(nodes) => {
            nodes.iter().for_each(|node| find_slow(node, slow));
        }
        // rust-rsc puts a client component in a boundary of its own. The app has
        // none there.
        Node::Suspense(boundary) if boundary.is_of_client() => {
            if boundary.hides_an_open_promise() {
                if let Node::Element(element) = &boundary.content {
                    if let ElementType::Client(client) = &element.kind {
                        slow.push(Slow::Client(client.id.to_string()));
                    }
                }
            }
            find_slow(&boundary.content, slow);
        }
        // A `<Suspense>` shows its fallback for whatever is in it.
        _ => {}
    }
}

fn find_slow_in(value: &Value, slow: &mut Vec<Slow>) {
    match value {
        Value::Node(node) => find_slow(node, slow),
        Value::Array(items) => items.iter().for_each(|item| find_slow_in(item, slow)),
        Value::Object(props) => {
            for (_, value) in props.iter() {
                find_slow_in(value, slow);
            }
        }
        _ => {}
    }
}

/// Shorter than this, nobody sees that the page has waited.
const NOTICED: Duration = Duration::from_millis(50);

/// For the developer: what the page has waited for, unless that is cached from now on.
fn waited(slow: &[Slow], time: Duration) -> Option<Waited> {
    let mut parts: Vec<String> = Vec::new();
    for slow in slow {
        let part = match slow {
            Slow::Component(name) if is_cached(name) => continue,
            Slow::Component(name) => format!("`{}`", name_of(name)),
            Slow::Client(name) => format!("a promise given to `<{name}>`"),
        };
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    let ms = u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
    (time >= NOTICED && !parts.is_empty()).then_some(Waited { ms, parts })
}

/// `parts::Part` for `app::parts::Part::{{closure}}`.
pub(crate) fn name_of(future: &str) -> &str {
    let name = function_of(future);
    name.split_once("::").map_or(name, |(_, name)| name)
}

/// Stands for React's `<Fragment>`, which rust-rsc cannot write with a key.
pub(crate) const FRAGMENT: &str = "inertia-rsc:fragment";

/// Far above the numbers rust-rsc gives to rows.
pub(crate) const FIRST_FUNCTION: u32 = 0x100_0000;

/// Completes rust-rsc's output with what rust-rsc cannot write. One for each
/// piece of content, because it numbers rows.
#[derive(Debug)]
pub(crate) struct Writer {
    next_row: u32,
}

impl Writer {
    pub(crate) fn new() -> Self {
        Self {
            next_row: FIRST_FUNCTION,
        }
    }

    /// A chunk of rust-rsc's output, with React's own fragments and functions in
    /// it. Text and props cannot look like a fragment: rust-rsc writes their
    /// quotes as `\"`, and a string that is only `$` as `"$$"`.
    pub(crate) fn text(&mut self, chunk: &[u8]) -> String {
        let text = String::from_utf8_lossy(chunk).replace(
            &format!("[\"$\",\"{FRAGMENT}\","),
            "[\"$\",\"$Sreact.fragment\",",
        );
        actions::link(text, &mut self.next_row)
    }
}

/// The version of [`ServerContent`]'s form, known to the npm package too.
const FORMAT: u8 = 2;

/// Everything, including the content of each `<Suspense>`.
async fn complete(node: impl IntoNode, options: RenderOptions) -> laravel::Result<String> {
    // rust-rsc writes a failure into otherwise successful output. Nothing has
    // been sent yet, so return an error instead: the first one that is not an expected
    // outcome such as a 404, or else the first. The others are only reported.
    let failures = Arc::new(Mutex::new(Vec::new()));
    let seen = failures.clone();
    let options = options.on_error(move |error| {
        let error = match &error.laravel {
            Some(_) => error.to_laravel(),
            None => RenderFailed::now(error.with_place(", ")).into(),
        };
        let mut failures = seen.lock().unwrap_or_else(PoisonError::into_inner);
        failures.push(error);
        None
    });
    let flight = render_to_string_with(node, options).await;
    let mut failures =
        std::mem::take(&mut *failures.lock().unwrap_or_else(PoisonError::into_inner));
    if failures.is_empty() {
        return Ok(Writer::new().text(flight.as_bytes()));
    }
    let worst = failures
        .iter()
        .position(|error| error.status().is_server_error())
        .or_else(|| failures.iter().position(|error| error.is::<RedirectTo>()))
        .unwrap_or(0);
    let worst = failures.remove(worst);
    failures.into_iter().for_each(laravel::report);
    Err(worst)
}

/// A server component failed while it was being rendered.
#[derive(Debug, Clone)]
pub struct RenderFailed {
    message: String,
    id: Option<String>,
}

impl RenderFailed {
    /// Before anything was sent: Laravel shows its error page.
    pub(crate) fn now(message: String) -> Self {
        Self { message, id: None }
    }

    /// After the page was sent. In production the browser only gets the id.
    fn later(error: &RenderError) -> (Self, String) {
        // rust-rsc sends an id that the app chose rather than this one.
        let id = error
            .digest
            .clone()
            .unwrap_or_else(|| laravel::str::random(10));
        let failure = Self {
            message: error.with_place(", "),
            id: Some(id.clone()),
        };
        (failure, id)
    }

    /// The id the browser has as `error.digest`, when the page was already sent.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }
}

impl fmt::Display for RenderFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a server component failed to render: {}", self.message)?;
        match &self.id {
            Some(id) => write!(f, " (id {id})"),
            None => Ok(()),
        }
    }
}
impl std::error::Error for RenderFailed {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rust_rsc::{client, client_with_children, el, render_to_string, suspense, Props};

    fn page() -> Node {
        el(
            "main",
            (),
            (
                el("h1", (), "$5 & <b>"),
                suspense("wait", async { el("p", (), "slow") }),
            ),
        )
    }

    #[tokio::test]
    async fn output_is_what_rust_rsc_writes() {
        let flight = complete(page(), RenderOptions::new()).await.unwrap();
        assert_eq!(flight, render_to_string(page()).await);
    }

    /// A client component that gets a promise.
    fn chart() -> Node {
        let promise = crate::rust_rsc::lazy(async { "x" });
        let props = Props::new().with("stats", Value::Promise(Box::new(promise)));
        client("Chart", props)
    }

    fn suspends_the_page(node: &Node) -> bool {
        let mut slow = Vec::new();
        find_slow(node, &mut slow);
        !slow.is_empty()
    }

    #[test]
    fn what_a_page_waits_for_has_a_name() {
        #[allow(non_snake_case)]
        async fn Exif() -> Node {
            Node::Empty
        }
        let mut slow = Vec::new();
        let twice = || crate::rust_rsc::lazy(Exif());
        find_slow(&el("main", (), (twice(), twice(), chart())), &mut slow);
        let long = waited(&slow, Duration::from_millis(70)).unwrap();
        assert_eq!(long.ms, 70);
        let [exif, chart] = &*long.parts else {
            panic!("{long:?}")
        };
        assert!(exif.starts_with("`render::tests::") && exif.ends_with("::Exif`"));
        assert_eq!(chart, "a promise given to `<Chart>`");
        assert_eq!(waited(&slow, Duration::from_millis(20)), None);
        assert_eq!(waited(&[], Duration::from_millis(70)), None);
    }

    /// React's development client reads these rows: see `flushComponentPerformance` in it.
    #[tokio::test]
    async fn in_development_the_browser_hears_when_a_component_ran() {
        #[allow(non_snake_case)]
        async fn Exif<T>(_of: T) -> Node {
            tokio::time::sleep(Duration::from_millis(20)).await;
            Node::Empty
        }
        let page = || el("main", (), crate::rust_rsc::lazy(Exif(String::new())));
        let flight = render_to_string_with(page(), RenderOptions::new().timed(true)).await;
        let about: Vec<_> = flight.lines().filter(|row| row.contains(":D{")).collect();
        let [start, name, end] = &*about else {
            panic!("{flight}")
        };
        let ms = |row: &str| -> f64 {
            let number = row.split("\"time\":").nth(1).unwrap();
            number.trim_end_matches('}').parse().unwrap()
        };
        assert!(name.ends_with(r#":D{"name":"Exif","env":"Server","key":null}"#));
        assert!((19.0..500.0).contains(&(ms(end) - ms(start))), "{flight}");
        // First, so that the browser waits for the end before it draws them.
        assert!(flight.starts_with(":N1"), "{flight}");
        // The rest is as it was.
        let rest = flight
            .lines()
            .filter(|row| !row.contains(":D{") && !row.starts_with(":N"));
        assert!(rest.eq(render_to_string(page()).await.lines()));
    }

    #[test]
    fn a_promise_with_nothing_around_it_makes_the_page_wait() {
        assert!(suspends_the_page(&chart()));
        assert!(suspends_the_page(&el("main", (), chart())));
        let tabs = |panel: Value| client("Tabs", Props::new().with("panel", panel));
        assert!(suspends_the_page(&tabs(chart().into())));
        assert!(suspends_the_page(&tabs(Value::Array(vec![chart().into()]))));
        assert!(!suspends_the_page(&tabs("text".into())));
        assert!(!suspends_the_page(&suspense("wait", async { chart() })));
    }

    /// Only the app's fallback has something to show, also through another client component.
    #[tokio::test]
    async fn inside_suspense_no_empty_boundary_hides_the_fallback() {
        let card = || client_with_children("Card", (), chart());
        let flight = complete(
            suspense("LOADING", async move { card() }),
            RenderOptions::new(),
        )
        .await;
        let flight = flight.unwrap();
        assert!(!flight.contains("\"fallback\":null"), "{flight}");
        let flight = complete(card(), RenderOptions::new()).await.unwrap();
        assert!(flight.contains("\"fallback\":null"), "{flight}");
    }

    #[tokio::test]
    async fn a_panic_in_a_slow_part_is_an_error() {
        async fn broken() -> Node {
            tokio::task::yield_now().await;
            panic!("no database")
        }
        let node = el("main", (), suspense("wait", async { broken().await }));
        let error = complete(node, RenderOptions::new()).await.unwrap_err();
        assert!(error.to_string().contains("no database"), "{error}");
    }

    /// A visitor can only name the id, so it must be in the log.
    #[test]
    fn a_later_failure_is_logged_with_the_id_the_browser_gets() {
        let (failure, id) = RenderFailed::later(&RenderError::new("no database"));
        assert_eq!(failure.id(), Some(&*id));
        assert_eq!(
            failure.to_string(),
            format!("a server component failed to render: no database (id {id})")
        );
        let chosen = RenderError::new("no database").with_digest("D-1");
        assert_eq!(RenderFailed::later(&chosen).1, "D-1");
    }

    #[tokio::test]
    async fn a_key_works_on_whatever_a_component_returns() {
        let pair = || crate::rust_rsc::fragment(["a", "b"]);
        let flight = complete(
            crate::rust_rsc::list([crate::keyed(pair(), 7)]),
            RenderOptions::new(),
        )
        .await
        .unwrap();
        assert_eq!(
            flight,
            "0:[[\"$\",\"$Sreact.fragment\",\"7\",{\"children\":[\"a\",\"b\"]}]]\n"
        );
        let imitation = "[\"$\",\"inertia-rsc:fragment\",";
        let flight = complete(el("p", (), imitation), RenderOptions::new())
            .await
            .unwrap();
        assert_eq!(flight, render_to_string(el("p", (), imitation)).await);
    }
}
