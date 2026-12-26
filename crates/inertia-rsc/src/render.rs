use std::convert::Infallible;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;
use rust_rsc::{render_to_string_with, IntoNode, RenderOptions};

use crate::middleware::Prepared;
use crate::ServerContent;

/// Renders server components for the current request. Take it as a handler
/// argument.
#[derive(Debug, Clone)]
pub struct Rsc {
    prepared: Option<Prepared>,
}

impl<S: Send + Sync> FromRequestParts<S> for Rsc {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(Rsc {
            prepared: parts.extensions.get().copied(),
        })
    }
}

impl Rsc {
    /// Render a server component into a value for an Inertia prop.
    ///
    /// Waits until everything is ready, including the content of each
    /// `<Suspense>`.
    ///
    /// # Errors
    ///
    /// Fails when any part of the content fails or panics. Pass the error on
    /// with `?`, and Laravel logs it and shows its error page.
    pub async fn render(&self, node: impl IntoNode) -> Result<ServerContent, RenderFailed> {
        let Some(prepared) = self.prepared else {
            return Err(RenderFailed(
                "`Rsc` needs its middleware: add `web.append(inertia_rsc::middleware!());` before Inertia's middleware".into(),
            ));
        };
        // Vite's dev server serves React's development build, which needs the
        // development form of the output. The refresh preamble is only there
        // while that server runs.
        let dev = !laravel::view::vite_react_refresh().as_str().is_empty();
        render(node, prepared.build, dev).await
    }
}

async fn render(
    node: impl IntoNode,
    build: &'static str,
    dev: bool,
) -> Result<ServerContent, RenderFailed> {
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
        None => Ok(ServerContent {
            version: 1,
            build,
            dev,
            flight,
        }),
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
        let content = render(page(), "b1", false).await.unwrap();
        assert_eq!(content.flight(), render_to_string(page()).await);
        assert_eq!(
            serde_json::to_value(&content).unwrap(),
            serde_json::json!({ "$rsc": 1, "build": "b1", "dev": false, "flight": content.flight() })
        );
    }

    #[tokio::test]
    async fn a_panic_in_a_slow_part_is_an_error() {
        async fn broken() -> Node {
            tokio::task::yield_now().await;
            panic!("no database")
        }
        let node = el("main", (), suspense("wait", async { broken().await }));
        let error = render(node, "b1", false).await.unwrap_err();
        assert!(error.to_string().contains("no database"), "{error}");
    }
}
