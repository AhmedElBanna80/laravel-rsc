//! Rendering entry points and the streaming driver they share.
//!
//! A render serializes the tree once, then runs its async parts concurrently.
//! Each part that finishes is handed to an [`Encoder`], which turns it into the next chunk of the response.

use std::panic::AssertUnwindSafe;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use bytes::Bytes;
use futures_util::future::{BoxFuture, FutureExt};
use futures_util::stream::{FuturesUnordered, Stream, StreamExt};

use super::flight::{FlightEncoder, FlightWriter};
use super::node::{Element, IntoNode, LazyFuture, Node, RenderError};

type ErrorHook = Arc<dyn Fn(&RenderError) -> Option<String> + Send + Sync>;
type ClientHook = Arc<dyn Fn(&str, &Element) + Send + Sync>;

/// Options for [`render_with`] and the HTML renderers.
#[derive(Clone, Default)]
pub struct RenderOptions {
    pub(crate) dev: bool,
    pub(crate) timed: bool,
    pub(crate) on_error: Option<ErrorHook>,
    pub(crate) on_client: Option<ClientHook>,
}

impl RenderOptions {
    /// Default options: production mode, error messages stay on the server.
    pub fn new() -> Self {
        Self::default()
    }

    /// In dev mode, error messages are sent to the browser so React's error
    /// overlay can show them. Never enable this in production.
    pub fn dev(mut self, dev: bool) -> Self {
        self.dev = dev;
        self
    }

    /// Tell React's development client when each async component started and ended. It shows them
    /// in the browser's Performance panel.
    pub(crate) fn timed(mut self, timed: bool) -> Self {
        self.timed = timed;
        self
    }

    /// Called for every error in streamed content, for example to log it.
    /// Return a digest (an id sent to the browser as `error.digest`) or `None`
    /// to use the default digest, a hash of the message.
    pub fn on_error<F>(mut self, hook: F) -> Self
    where
        F: Fn(&RenderError) -> Option<String> + Send + Sync + 'static,
    {
        self.on_error = Some(Arc::new(hook));
        self
    }

    /// Called for every client component that is written, with its name.
    pub(crate) fn on_client<F>(mut self, hook: F) -> Self
    where
        F: Fn(&str, &Element) + Send + Sync + 'static,
    {
        self.on_client = Some(Arc::new(hook));
        self
    }
}

/// Render a node to a stream of Flight chunks.
///
/// The first chunk holds everything that is ready immediately. Each Suspense
/// boundary or lazy block then arrives as its own chunk as soon as it
/// finishes; they run concurrently.
pub fn render(node: impl IntoNode) -> RscStream {
    render_with(node, RenderOptions::default())
}

/// [`render`] with options.
pub fn render_with(node: impl IntoNode, options: RenderOptions) -> RscStream {
    let encoder = FlightEncoder(FlightWriter::new(options));
    RscStream::new(encoder, node.into_node())
}

/// Render everything, waiting for all streamed content, and return the full
/// Flight payload as a string. Useful for tests and static generation.
pub async fn render_to_string(node: impl IntoNode) -> String {
    render_to_string_with(node, RenderOptions::default()).await
}

/// [`render_to_string`] with options.
pub async fn render_to_string_with(node: impl IntoNode, options: RenderOptions) -> String {
    render_with(node, options).into_string().await
}

/// Turns a render into response chunks. See the module docs.
pub(crate) trait Encoder: Send + 'static {
    /// The first chunk, for the root node.
    fn start(&mut self, root: Node) -> String;
    /// The chunk for a lazy row that finished.
    fn resolve(&mut self, id: u32, result: Result<Node, RenderError>) -> String;
    /// The last chunk, after every row has finished.
    fn finish(&mut self) -> String;
    /// Futures for the lazy rows serialized since the last call.
    /// Each with the type of its future, which has its name.
    fn take_pending(&mut self) -> Vec<(u32, &'static str, LazyFuture)>;
}

/// A stream of Flight chunks from [`render_with`].
pub struct RscStream {
    inner: Pin<Box<dyn Stream<Item = Bytes> + Send>>,
}

impl RscStream {
    fn new(encoder: impl Encoder, root: Node) -> Self {
        let state = DriverState {
            encoder,
            root: Some(root),
            pending: FuturesUnordered::new(),
            finished: false,
        };
        Self {
            inner: Box::pin(futures_util::stream::unfold(state, next_chunk)),
        }
    }

    /// Wait for the whole response and return it as a string.
    pub async fn into_string(mut self) -> String {
        let mut out = String::new();
        while let Some(chunk) = self.next().await {
            out.push_str(std::str::from_utf8(&chunk).expect("rendered output is UTF-8"));
        }
        out
    }
}

impl Stream for RscStream {
    type Item = Bytes;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Bytes>> {
        self.inner.as_mut().poll_next(cx)
    }
}

impl std::fmt::Debug for RscStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RscStream").finish_non_exhaustive()
    }
}

/// `None`: the row is left out of a page that is being stored.
type PendingRow = BoxFuture<'static, (u32, Option<Result<Node, RenderError>>)>;

struct DriverState<E> {
    encoder: E,
    root: Option<Node>,
    pending: FuturesUnordered<PendingRow>,
    finished: bool,
}

async fn next_chunk<E: Encoder>(mut state: DriverState<E>) -> Option<(Bytes, DriverState<E>)> {
    loop {
        let chunk = if let Some(root) = state.root.take() {
            state.encoder.start(root)
        } else if let Some((id, result)) = state.pending.next().await {
            match result {
                Some(result) => state.encoder.resolve(id, result),
                None => String::new(),
            }
        } else if !state.finished {
            state.finished = true;
            state.encoder.finish()
        } else {
            return None;
        };
        for (id, name, future) in state.encoder.take_pending() {
            state.pending.push(contain_panics(id, name, future));
        }
        // An encoder may hold output back (HTML waits for its shell).
        if !chunk.is_empty() {
            return Some((Bytes::from(chunk), state));
        }
    }
}

pub(crate) fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    let text = panic.downcast_ref::<&str>().map(ToString::to_string);
    text.or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "server component panicked".to_string())
}

/// A panic in a server component becomes a render error for its row instead
/// of taking down the whole response.
fn contain_panics(id: u32, name: &'static str, future: LazyFuture) -> PendingRow {
    let result = AssertUnwindSafe(future)
        .catch_unwind()
        .map(|result| result.unwrap_or_else(|panic| Err(RenderError::new(panic_message(&*panic)))));
    crate::stored::part(name, result, crate::render::left_out)
        .map(move |result| (id, result))
        .boxed()
}
