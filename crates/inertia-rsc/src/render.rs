use std::convert::Infallible;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use futures_util::{FutureExt, StreamExt};
use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;
use rust_rsc::{render_to_string_with, render_with, IntoNode, RenderOptions};

use crate::middleware::{Kind, Prepared};
use crate::stream::Rows;
use crate::ServerContent;

/// Renders server components for the current request. Take it as a handler
/// argument.
#[derive(Debug, Clone)]
pub struct Rsc {
    prepared: Option<Arc<Prepared>>,
}

impl<S: Send + Sync> FromRequestParts<S> for Rsc {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(Rsc {
            prepared: parts.extensions.get().cloned(),
        })
    }
}

impl Rsc {
    /// Render a server component into a value for an Inertia prop.
    ///
    /// Returns as soon as everything outside `<Suspense>` is ready. The content
    /// of each `<Suspense>` follows when it is ready, while its fallback shows.
    /// Partial reloads, deferred props and requests other than `GET` cannot
    /// stream: for those it waits for everything.
    ///
    /// When a visitor navigates to the page, the browser makes two requests and
    /// the handler runs for both. A handler that renders several pieces of
    /// content must render them in the same order each time.
    ///
    /// # Errors
    ///
    /// Fails when the middleware is missing, and, where it waits for everything,
    /// when any part fails or panics. Pass the error on with `?`, and Laravel
    /// logs it and shows its error page. A part that fails after the page has
    /// been sent is reported to Laravel, and the page shows its `errorFallback`.
    pub async fn render(&self, node: impl IntoNode) -> Result<ServerContent, RenderFailed> {
        let Some(prepared) = &self.prepared else {
            return Err(RenderFailed(
                "`Rsc` needs its middleware: add `web.append(inertia_rsc::middleware!());` before Inertia's middleware".into(),
            ));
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
            flight,
            open: open.then_some(number),
        };
        if prepared.kind == Kind::Complete {
            return Ok(content(complete(node, dev).await?, false));
        }

        let options = RenderOptions::new().dev(dev).on_error(|error| {
            laravel::report(RenderFailed(error.message.clone()));
            None
        });
        let mut rows = render_with(node, options);
        if prepared.kind == Kind::Stream {
            prepared.leave(number, Rows::produce(rows));
            return Ok(content(String::new(), false)); // Not sent.
        }
        // Whatever is ready now belongs to the first piece.
        let mut first = String::new();
        loop {
            match rows.next().now_or_never() {
                Some(Some(row)) => first.push_str(&String::from_utf8_lossy(&row)),
                Some(None) => return Ok(content(first, false)),
                None => break,
            }
        }
        if prepared.kind == Kind::FirstVisit {
            prepared.leave(number, Rows::produce(rows));
        }
        Ok(content(first, true))
    }
}

/// The version of [`ServerContent`]'s form, known to the npm package too.
const FORMAT: u8 = 2;

/// Everything, including the content of each `<Suspense>`.
async fn complete(node: impl IntoNode, dev: bool) -> Result<String, RenderFailed> {
    // rust-rsc writes a failure into otherwise successful output. Nothing has
    // been sent yet, so report the first one as an error instead.
    let failure = Arc::new(Mutex::new(None));
    let seen = failure.clone();
    let options = RenderOptions::new().dev(dev).on_error(move |error| {
        let mut first = seen.lock().unwrap_or_else(PoisonError::into_inner);
        first.get_or_insert_with(|| error.message.clone());
        None
    });
    let flight = render_to_string_with(node, options).await;
    let failure = failure
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    match failure {
        Some(message) => Err(RenderFailed(message)),
        None => Ok(flight),
    }
}

/// A server component failed while it was being rendered.
#[derive(Debug, Clone)]
pub struct RenderFailed(String);

impl fmt::Display for RenderFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a server component failed to render: {}", self.0)
    }
}
impl std::error::Error for RenderFailed {}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_rsc::{el, render_to_string, suspense, Node};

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
        let flight = complete(page(), false).await.unwrap();
        assert_eq!(flight, render_to_string(page()).await);
    }

    #[tokio::test]
    async fn a_panic_in_a_slow_part_is_an_error() {
        async fn broken() -> Node {
            tokio::task::yield_now().await;
            panic!("no database")
        }
        let node = el("main", (), suspense("wait", async { broken().await }));
        let error = complete(node, false).await.unwrap_err();
        assert!(error.to_string().contains("no database"), "{error}");
    }
}
