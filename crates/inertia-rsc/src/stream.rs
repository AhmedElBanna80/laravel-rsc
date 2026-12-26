//! Sending rows that become ready after the response has started.

use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_util::stream::{self, select_all, Stream, StreamExt};
use laravel::axum::body::{to_bytes, Body};
use laravel::axum::http::header::{
    CACHE_CONTROL, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_TYPE, ETAG,
};
use laravel::axum::http::{self, HeaderMap, HeaderValue, StatusCode};
use laravel::http::Response;
use rust_rsc::RscStream;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// The rows of one piece of content, produced by a task of their own: the slow
/// work goes on while Node renders the page. The task has the request's
/// context, so Laravel's helpers work in it. Dropping this stops the task.
#[derive(Debug)]
pub(crate) struct Rows {
    rows: mpsc::UnboundedReceiver<Option<String>>,
    task: JoinHandle<()>,
}

impl Rows {
    /// Every row still to come from `source`, then `None`.
    pub(crate) fn produce(mut source: RscStream) -> Self {
        // No limit on rows in flight: they exist in memory either way, and the
        // number of them is the number of <Suspense> elements.
        let (send, rows) = mpsc::unbounded_channel();
        let task = laravel::task::spawn(async move {
            while let Some(row) = source.next().await {
                let row = String::from_utf8_lossy(&row).into_owned();
                if send.send(Some(row)).is_err() {
                    return;
                }
            }
            let _ = send.send(None);
        });
        Self { rows, task }
    }
}

impl Drop for Rows {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Stream for Rows {
    type Item = Option<String>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rows.poll_recv(cx)
    }
}

/// `[number, row]` as JSON for each row, in the order they become ready.
/// A `null` row ends that piece of content.
fn numbered(streams: Vec<(u32, Rows)>) -> impl Stream<Item = String> {
    select_all(streams.into_iter().map(|(number, rows)| {
        rows.map(move |row| serde_json::to_string(&(number, row)).expect("strings serialize"))
    }))
}

/// First visit: Inertia's HTML, then a script per row, then the closing tags.
pub(crate) async fn after_html(
    response: Response,
    streams: Vec<(u32, Rows)>,
) -> laravel::Result<Response> {
    let (mut parts, body) = response.into_http().into_parts();
    let html = parts
        .headers
        .get(CONTENT_TYPE)
        .is_some_and(|value| value.as_bytes().starts_with(b"text/html"));
    // The handler may have rendered content and then answered with something else.
    if parts.status != StatusCode::OK || !html || parts.headers.contains_key(CONTENT_ENCODING) {
        return Ok(Response::from_http(http::Response::from_parts(parts, body)));
    }
    let html = String::from_utf8(to_bytes(body, usize::MAX).await?.into())?;
    let (page, end) = html.split_at(html.rfind("</body>").unwrap_or(html.len()));

    let nonce = laravel::view::csp_nonce();
    let script = script_tag(nonce.as_deref());
    let page = scripts_last(page);
    let end = end.to_owned();
    let rows = numbered(streams).map(move |row| {
        // A row may hold `</script>` or `<!--`.
        let row = row.replace('<', "\\u003c");
        format!("{script}(self.__rsc=self.__rsc||[]).push({row})</script>")
    });
    let chunks = stream::iter([page]).chain(rows).chain(stream::iter([end]));

    stays_open(&mut parts.headers);
    Ok(streamed(parts, chunks))
}

/// Stream request: the rows alone, one JSON line each.
pub(crate) fn instead_of_json(response: Response, streams: Vec<(u32, Rows)>) -> Response {
    let (mut parts, body) = response.into_http().into_parts();
    // A redirect, an error, or a notice that the assets are out of date.
    if parts.status != StatusCode::OK {
        return Response::from_http(http::Response::from_parts(parts, body));
    }
    stays_open(&mut parts.headers);
    parts.headers.remove("x-inertia");
    parts.headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/x-ndjson; charset=utf-8"),
    );
    streamed(parts, numbered(streams).map(|row| row + "\n"))
}

fn streamed(
    parts: http::response::Parts,
    chunks: impl Stream<Item = String> + Send + 'static,
) -> Response {
    let body = Body::from_stream(chunks.map(Ok::<_, Infallible>));
    Response::from_http(http::Response::from_parts(parts, body))
}

fn stays_open(headers: &mut HeaderMap) {
    headers.remove(CONTENT_LENGTH);
    headers.remove(ETAG);
    headers.insert("x-accel-buffering", HeaderValue::from_static("no"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
}

fn script_tag(nonce: Option<&str>) -> String {
    match nonce {
        Some(nonce) => format!(
            "<script nonce=\"{}\">",
            nonce.replace('&', "&amp;").replace('"', "&quot;")
        ),
        None => "<script>".to_owned(),
    }
}

/// A module script waits for the end of the document, which now comes after the
/// last slow part. `async` lifts that, but the script must still find the page
/// around it, so the module scripts also move to the end of the page.
///
/// `async` gives up the order between scripts too. That matters on Vite's dev
/// server only: the app's script fails when it runs before React's refresh
/// preamble. There, each script with a `src` becomes one that waits for it.
fn scripts_last(html: &str) -> String {
    const MODULE: &str = "<script type=\"module\"";
    const END: &str = "</script>";
    let development = html.contains("$RefreshReg$");
    let mut rest = html;
    let mut page = String::with_capacity(html.len() + 256);
    let mut scripts = String::new();
    while let Some(start) = rest.find(MODULE) {
        let script = &rest[start + MODULE.len()..];
        let Some(end) = script.find(END) else { break };
        page.push_str(&rest[..start]);
        let (script, after) = script.split_at(end + END.len());
        scripts.push_str(MODULE);
        scripts.push_str(" async");
        let changed = development.then(|| waiting(script)).flatten();
        scripts.push_str(changed.as_deref().unwrap_or(script));
        rest = after;
    }
    page + rest + &scripts
}

/// ` src="URL" nonce="…"></script>…` with the URL imported after the preamble.
fn waiting(script: &str) -> Option<String> {
    let (attributes, rest) = script.split_once('>')?;
    let (before, source) = attributes.split_once(" src=\"")?;
    let (url, after) = source.split_once('"')?;
    Some(format!(
        "{before}{after}>while(!window.$RefreshReg$)await new Promise(r=>setTimeout(r));\
         await import(\"{url}\"){rest}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_scripts_come_last() {
        let html = r#"<script type="module" src="/a.js"></script><script src="/b.js"></script><p>"#;
        assert_eq!(
            scripts_last(html),
            r#"<script src="/b.js"></script><p><script type="module" async src="/a.js"></script>"#
        );
    }

    #[test]
    fn on_the_dev_server_scripts_wait_for_the_preamble() {
        let html = concat!(
            r#"<script type="module" nonce="n">window.$RefreshReg$ = () => {};</script>"#,
            r#"<script type="module" src="http://localhost:5173/app.tsx" nonce="n"></script><p>"#
        );
        assert_eq!(
            scripts_last(html),
            concat!(
                r#"<p><script type="module" async nonce="n">window.$RefreshReg$ = () => {};</script>"#,
                r#"<script type="module" async nonce="n">while(!window.$RefreshReg$)await new Promise(r=>setTimeout(r));"#,
                r#"await import("http://localhost:5173/app.tsx")</script>"#
            )
        );
    }

    #[test]
    fn a_nonce_cannot_leave_its_attribute() {
        assert_eq!(script_tag(Some("a\"b")), "<script nonce=\"a&quot;b\">");
    }
}
