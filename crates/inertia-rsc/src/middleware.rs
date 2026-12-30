use std::path::Path;
use std::sync::{Arc, Mutex, Once, PoisonError, RwLock};

use laravel::axum::body::{to_bytes, Body};
use laravel::axum::http::{self, HeaderMap, Method};
use laravel::http::{Middleware, Next, Request, Response};
use serde_json::json;

use crate::actions::{self, Outcome};
use crate::after::Answering;
use crate::call::{self, Call};
use crate::node;
use crate::once;
use crate::report::{self, ErrorKind, RequestError};
use crate::stored::{Current, StoredPage};
use crate::stream::{self, Rows};
use crate::typescript;

/// Prepares each request for [`Rsc`](crate::Rsc), and sends slow
/// `<Suspense>` parts after the page. Runs actions in front of the page they were
/// called on. Added by [`install!`](crate::install!).
#[derive(Debug, Clone)]
pub struct RscMiddleware {
    build: &'static str,
    /// The app's folder on the machine that compiled it.
    app: &'static str,
}

/// What a request can do with slow parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The answer is an HTML document, which can stay open for them.
    FirstVisit,
    /// The answer is JSON, which cannot, for an app that has an HTTP client of its
    /// own. The browser asks for them next.
    Visit,
    /// The browser fetches a page in advance, only as far as it is ready at once. When the
    /// visitor goes there it asks for the page itself.
    Shell,
    /// The browser asks for them, after a `Visit`.
    Stream,
    /// The browser reads the page and then the rows of its slow parts, line by line.
    Lines,
    /// A crawler: wait for them. One that fails is a gap in the page, as it is for
    /// a visitor.
    Crawler,
    /// A partial reload or a form: wait for them.
    Complete,
    /// The document of a page that will be stored: wait for what is the same for everyone.
    Stored,
    /// The same page for a visit.
    StoredVisit,
}

impl Kind {
    fn of(method: &Method, headers: &HeaderMap) -> Self {
        if !matches!(*method, Method::GET | Method::HEAD) {
            Kind::Complete
        } else if headers.contains_key("x-rsc-stream") {
            Kind::Stream
        } else if headers.contains_key("x-inertia-partial-component") {
            Kind::Complete
        } else if headers.contains_key("x-inertia") && headers.contains_key("x-rsc-shell") {
            Kind::Shell
        } else if headers.contains_key("x-inertia") && headers.contains_key("x-rsc-visit") {
            Kind::Lines
        } else if headers.contains_key("x-inertia") || *method == Method::HEAD {
            Kind::Visit
        } else if is_crawler(headers) {
            Kind::Crawler
        } else {
            Kind::FirstVisit
        }
    }
}

/// Words in the `User-Agent` of crawlers and link previews, for [`install!`](crate::install!).
pub const CRAWLERS: [&str; 7] = [
    "bot",
    "crawl",
    "spider",
    "slurp",
    "facebookexternalhit",
    "whatsapp",
    "embedly",
];

/// The app's own list, in small letters.
static OWN_CRAWLERS: RwLock<Option<Vec<String>>> = RwLock::new(None);

#[doc(hidden)]
pub fn set_crawlers<T: AsRef<str>>(crawlers: impl IntoIterator<Item = T>) {
    let crawlers = crawlers.into_iter();
    let crawlers = crawlers.map(|name| name.as_ref().to_ascii_lowercase());
    let mut own = OWN_CRAWLERS.write().unwrap_or_else(PoisonError::into_inner);
    *own = Some(crawlers.collect());
}

/// Crawlers and link previews may not run scripts, which put slow parts in place.
pub(crate) fn is_crawler(headers: &HeaderMap) -> bool {
    let agent = headers
        .get(http::header::USER_AGENT)
        .and_then(|agent| agent.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let own = OWN_CRAWLERS.read().unwrap_or_else(PoisonError::into_inner);
    match &*own {
        Some(own) => own.iter().any(|name| agent.contains(name)),
        None => CRAWLERS.iter().any(|name| agent.contains(name)),
    }
}

/// What the middleware leaves in the request, shared with every `Rsc` in it.
#[derive(Debug)]
pub(crate) struct Prepared {
    pub(crate) build: &'static str,
    pub(crate) kind: Kind,
    /// Path and query, for the browser's request for the slow parts.
    pub(crate) url: String,
    /// Different for each request.
    pub(crate) id: String,
    /// The `<Slot>` of another page that this one is shown in.
    pub(crate) slot_name: Option<String>,
    /// The page is not for a visitor.
    pub(crate) stored: Option<Arc<StoredPage>>,
    /// As it is registered, such as `/photos/{photo}`.
    pub(crate) route: Option<String>,
    slot: Mutex<Slot>,
}

#[derive(Debug, Default)]
struct Slot {
    renders: u32,
    streams: Vec<(u32, Rows)>,
    /// Node writes a script of the app, which needs the CSP nonce.
    script: bool,
}

impl Prepared {
    pub(crate) fn new(build: &'static str, kind: Kind, url: String) -> Self {
        Self {
            build,
            kind,
            url,
            id: laravel::str::random(16),
            slot_name: None,
            stored: None,
            route: None,
            slot: Mutex::default(),
        }
    }

    /// The number of the next piece of content in this request.
    pub(crate) fn number(&self) -> u32 {
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        slot.renders += 1;
        slot.renders
    }

    pub(crate) fn leave(&self, number: u32, rows: Rows) {
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        slot.streams.push((number, rows));
    }

    pub(crate) fn expects_nonce(&self) {
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        slot.script = true;
    }

    /// Node puts it where the CSP nonce goes, if a script of the app needs one: see script.tsx.
    pub(crate) fn place_of_nonce(&self) -> Option<String> {
        let slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        slot.script.then(|| self.id.clone())
    }

    /// The document with the real nonce, if a script of the app needs it.
    async fn with_nonce(&self, response: Response) -> laravel::Result<Response> {
        let slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        if !std::mem::take(&mut { slot }.script) {
            return Ok(response);
        }
        let nonce = stream::nonce_attribute(laravel::view::csp_nonce().as_deref());
        let (mut parts, body) = response.into_http().into_parts();
        let body = to_bytes(body, usize::MAX).await?;
        let body = match std::str::from_utf8(&body) {
            Ok(html) => Body::from(html.replace(&format!(" nonce=\"{}\"", self.id), &nonce)),
            Err(_) => Body::from(body),
        };
        parts.headers.remove(http::header::CONTENT_LENGTH);
        Ok(Response::from_http(http::Response::from_parts(parts, body)))
    }

    fn take(&self) -> Vec<(u32, Rows)> {
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut slot.streams)
    }
}

impl RscMiddleware {
    #[doc(hidden)]
    pub fn new(build: &'static str, app: &'static str) -> Self {
        // Reads the program, so not while the first visitor waits.
        std::thread::spawn(crate::use_cache::build);
        actions::all_have_their_own_name();
        Self { build, app }
    }
}

impl Middleware for RscMiddleware {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        // Not when the app starts: its configuration cannot be read then.
        if cfg!(debug_assertions) && laravel::config().app.env.is_local() {
            static WRITE: Once = Once::new();
            WRITE.call_once(|| typescript::write(Path::new(self.app)));
        }
        let answering = Answering::start().await;
        let response = self.answer(request, next).await?;
        Ok(answering.until_sent(response))
    }
}

impl RscMiddleware {
    async fn answer(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let Some(call) = request.extension::<Arc<Call>>().cloned() else {
            let kind = match request.extension::<Arc<StoredPage>>() {
                Some(_) if request.headers().contains_key("x-inertia") => Kind::StoredVisit,
                Some(_) => Kind::Stored,
                None => Kind::of(request.method(), request.headers()),
            };
            let request = request.into_http();
            let (response, prepared) = self.page(request, kind, next).await;
            // Dropping rows cancels the work behind them.
            let streams = prepared.take();
            let mut response = prepared.with_nonce(response).await?;
            if matches!(kind, Kind::FirstVisit | Kind::Crawler | Kind::Stored) {
                let at = RequestError {
                    url: &prepared.url,
                    route: prepared.route.as_deref(),
                    kind: ErrorKind::FirstHtml,
                    action: None,
                    digest: None,
                };
                response = node::watch(response, &at).await?;
            }
            return match kind {
                Kind::FirstVisit if !streams.is_empty() => {
                    stream::after_html(response, streams, &prepared.id).await
                }
                Kind::Lines if !streams.is_empty() => {
                    stream::after_page(response, streams, &prepared.id).await
                }
                Kind::Stored => stream::without_id(response, &prepared.id).await,
                Kind::Stream => stream::instead_of_json(response, streams, self.build).await,
                _ => Ok(response),
            };
        };

        let (parts, body) = request.into_http().into_parts();
        let page = parts.clone();
        let request = Request::from_http(http::Request::from_parts(parts, body));
        let route = request.current_route().map(|route| route.uri().to_owned());
        let outcome = actions::run(&call, request).await;
        once::forget().await; // Also for the page of an error.
        if let Err(error) = &outcome {
            let at = RequestError {
                url: page.uri.path_and_query().map_or("/", |url| url.as_str()),
                route: route.as_deref(),
                kind: ErrorKind::Action,
                action: Some(&call.id),
                digest: None,
            };
            report::tell(error, &at);
        }
        let outcome = outcome?;
        if !call.from_script {
            // So that loading the page again does not send the form again.
            let url = match outcome {
                Outcome::Redirect { url, .. } => url,
                Outcome::Returned { .. } => Call::page(&page),
            };
            return see_other(&url);
        }
        match outcome {
            Outcome::Redirect { url, state } => {
                let mut head = json!({ "redirect": url });
                if let Some(state) = state {
                    head["state"] = state.into();
                }
                Ok(stream::answer(head))
            }
            Outcome::Returned {
                result,
                refresh: false,
            } => Ok(stream::answer(json!({ "result": result }))),
            Outcome::Returned { result, .. } => {
                let (response, prepared) = self.page(call::visit(page), Kind::Lines, next).await;
                stream::with_page(response, result, prepared.id.clone(), prepared.take()).await
            }
        }
    }

    /// The app's answer to a request for a page, and what its handler left behind.
    async fn page(
        &self,
        request: http::Request<Body>,
        kind: Kind,
        next: Next,
    ) -> (Response, Arc<Prepared>) {
        let request = Request::from_http(request);
        // Laravel keeps it outside the request, except for some routes.
        let route = request.current_route().map(|route| route.uri().to_owned());
        let mut request = request.into_http();
        let url = request
            .uri()
            .path_and_query()
            .map_or_else(|| "/".to_owned(), ToString::to_string);
        let mut prepared = Prepared::new(self.build, kind, url);
        prepared.stored = request.extensions().get().cloned();
        prepared.route = route;
        let slot = request.headers().get("x-rsc-slot");
        prepared.slot_name = slot.and_then(|name| Some(name.to_str().ok()?.to_owned()));
        let prepared = Arc::new(prepared);
        request.extensions_mut().insert(prepared.clone());
        if matches!(kind, Kind::FirstVisit | Kind::Lines | Kind::Stream) {
            // Middleware after this one must not compress what may have to be added to.
            request.headers_mut().remove(http::header::ACCEPT_ENCODING);
        }
        let (parts, body) = request.into_parts();
        Current::of_the_request().await.set(parts.clone());
        let request = http::Request::from_parts(parts, body);
        (next.run(Request::from_http(request)).await, prepared)
    }
}

fn see_other(url: &str) -> laravel::Result<Response> {
    let response = http::Response::builder()
        .status(http::StatusCode::SEE_OTHER)
        .header(http::header::LOCATION, url)
        .body(Body::empty())?;
    Ok(Response::from_http(response))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_told_apart() {
        let kind = |method: Method, names: &[&'static str]| {
            let headers = names.iter().map(|name| {
                (
                    laravel::axum::http::HeaderName::from_static(name),
                    laravel::axum::http::HeaderValue::from_static("1"),
                )
            });
            Kind::of(&method, &headers.collect())
        };
        assert_eq!(kind(Method::GET, &[]), Kind::FirstVisit);
        assert_eq!(kind(Method::HEAD, &[]), Kind::Visit);
        assert_eq!(
            kind(Method::GET, &["x-inertia", "x-rsc-visit"]),
            Kind::Lines
        );
        assert_eq!(
            kind(Method::GET, &["x-inertia", "x-rsc-shell"]),
            Kind::Shell
        );
        assert_eq!(kind(Method::GET, &["x-inertia"]), Kind::Visit);
        assert_eq!(
            kind(Method::GET, &["x-inertia", "x-rsc-stream"]),
            Kind::Stream
        );
        assert_eq!(
            kind(Method::GET, &["x-inertia", "x-inertia-partial-component"]),
            Kind::Complete
        );
        assert_eq!(kind(Method::POST, &["x-inertia"]), Kind::Complete);
        assert_eq!(kind(Method::POST, &["x-rsc-stream"]), Kind::Complete);
    }
}
