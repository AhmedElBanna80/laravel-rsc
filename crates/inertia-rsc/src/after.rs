//! Work for after the response, like Next.js's `after`.
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;
use laravel::axum::body::{Body, HttpBody};
use laravel::axum::http;
use laravel::http::Response;
use tokio::sync::watch;

/// Do `work` once the visitor has the whole response, with its slow parts. For what the
/// visitor need not wait for, such as counting visits:
///
/// ```ignore
/// after(async move { stats::count_visit(venue).await }).await;
/// ```
///
/// It works in a handler, a server component and an action. The work also runs when the
/// response is an error or a redirect, and when the visitor leaves early. It has the
/// request's context, but can no longer change the session or cookies. `work` returns nothing
/// or a `Result`; Laravel logs its error. Do not use it for what must not be lost
/// when the server stops: that is for Laravel's queue.
///
/// Outside a request to a page the work starts at once.
pub async fn after<F>(work: F)
where
    F: Future + Send + 'static,
    F::Output: Outcome,
{
    let mut done = Progress::current().await.0.subscribe();
    drop(laravel::task::spawn(async move {
        // It fails when nothing is left that could tell, which is after the response too.
        let _ = done.wait_for(|state| *state != State::Answering).await;
        work.await.report();
    }));
}

/// What the work of [`after`] can give.
#[doc(hidden)]
pub trait Outcome: Send {
    fn report(self);
}
impl Outcome for () {
    fn report(self) {}
}
impl Outcome for laravel::Result<()> {
    fn report(self) {
        if let Err(error) = self {
            laravel::report(error);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// No middleware of ours will tell.
    Unwatched,
    Answering,
    Answered,
}

/// The one of the request.
#[derive(Debug, Clone)]
struct Progress(watch::Sender<State>);

impl Progress {
    async fn current() -> Self {
        laravel::once(|| async { Self(watch::Sender::new(State::Unwatched)) }).await
    }
}

/// Dropped when the response has been sent, or will not be.
#[derive(Debug)]
pub(crate) struct Answering(Progress);

impl Answering {
    pub(crate) async fn start() -> Self {
        let response = Progress::current().await;
        response.0.send_replace(State::Answering);
        Self(response)
    }

    /// Until all of `response` has been sent.
    pub(crate) fn until_sent(self, response: Response) -> Response {
        let (parts, body) = response.into_http().into_parts();
        let body = Body::new(Watched { body, _until: self });
        Response::from_http(http::Response::from_parts(parts, body))
    }
}

impl Drop for Answering {
    fn drop(&mut self) {
        self.0 .0.send_replace(State::Answered);
    }
}

struct Watched {
    body: Body,
    _until: Answering,
}

impl HttpBody for Watched {
    type Data = Bytes;
    type Error = laravel::axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        Pin::new(&mut self.body).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> http_body::SizeHint {
        self.body.size_hint()
    }
}
