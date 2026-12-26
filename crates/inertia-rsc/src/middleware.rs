use std::path::Path;
use std::sync::{Arc, Mutex, Once, PoisonError};

use laravel::axum::http::{HeaderMap, Method};
use laravel::http::{Middleware, Next, Request, Response};

use crate::stream::{self, Rows};
use crate::typescript;

/// Prepares each request for [`Rsc`](crate::Rsc), and sends slow
/// `<Suspense>` parts after the page. Create it with
/// [`middleware!`](crate::middleware!).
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
    /// The answer is JSON, which cannot. The browser asks for them next.
    Visit,
    /// The browser asks for them, after a `Visit`.
    Stream,
    /// A partial reload or a form: wait for them.
    Complete,
}

impl Kind {
    fn of(method: &Method, headers: &HeaderMap) -> Self {
        if !matches!(*method, Method::GET | Method::HEAD) {
            Kind::Complete
        } else if headers.contains_key("x-rsc-stream") {
            Kind::Stream
        } else if headers.contains_key("x-inertia-partial-component") {
            Kind::Complete
        } else if headers.contains_key("x-inertia") || *method == Method::HEAD {
            Kind::Visit
        } else {
            Kind::FirstVisit
        }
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
    slot: Mutex<Slot>,
}

#[derive(Debug, Default)]
struct Slot {
    renders: u32,
    streams: Vec<(u32, Rows)>,
}

impl Prepared {
    pub(crate) fn new(build: &'static str, kind: Kind, url: String) -> Self {
        Self {
            build,
            kind,
            url,
            id: laravel::str::random(16),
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

    fn take(&self) -> Vec<(u32, Rows)> {
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut slot.streams)
    }
}

impl RscMiddleware {
    #[doc(hidden)]
    pub fn new(build: &'static str, app: &'static str) -> Self {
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
        let mut request = request.into_http();
        let kind = Kind::of(request.method(), request.headers());
        let url = request
            .uri()
            .path_and_query()
            .map_or_else(|| "/".to_owned(), ToString::to_string);
        let prepared = Arc::new(Prepared::new(self.build, kind, url));
        request.extensions_mut().insert(prepared.clone());

        let response = next.run(Request::from_http(request)).await;
        // Dropping rows cancels the work behind them.
        let streams = prepared.take();
        match kind {
            Kind::FirstVisit if !streams.is_empty() => stream::after_html(response, streams).await,
            Kind::Stream => stream::instead_of_json(response, streams, self.build).await,
            _ => Ok(response),
        }
    }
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
