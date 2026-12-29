//! Sending rows that become ready after the response has started.

use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll};

use crate::rust_rsc::RscStream;
use futures_util::stream::{self, select_all, Stream, StreamExt};
use laravel::axum::body::{to_bytes, Body};
use laravel::axum::http::header::{
    CACHE_CONTROL, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_TYPE, ETAG, SET_COOKIE,
};
use laravel::axum::http::{self, HeaderMap, HeaderValue};
use laravel::http::Response;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::node;
use crate::render::Writer;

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
    pub(crate) fn produce(mut source: RscStream, mut writer: Writer) -> Self {
        // No limit on rows in flight: they exist in memory either way, and the
        // number of them is the number of <Suspense> elements.
        let (send, rows) = mpsc::unbounded_channel();
        let task = laravel::task::spawn(crate::cache::carry(async move {
            while let Some(row) = source.next().await {
                let row = writer.text(&row);
                if send.send(Some(row)).is_err() {
                    return;
                }
            }
            let _ = send.send(None);
        }));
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

/// `[label, row]` as JSON for each row, in the order they become ready.
/// A `null` row ends that piece of content.
fn labelled<L: Serialize>(streams: Vec<(L, Rows)>) -> impl Stream<Item = String> {
    select_all(streams.into_iter().map(|(label, rows)| {
        rows.map(move |row| serde_json::to_string(&(&label, row)).expect("strings serialize"))
    }))
}

/// First visit: Inertia's HTML, then a script for each row, and the HTML that Node
/// makes of the rows, then the closing tags.
pub(crate) async fn after_html(
    response: Response,
    streams: Vec<(u32, Rows)>,
    id: &str,
) -> laravel::Result<Response> {
    let (mut parts, body) = response.into_http().into_parts();
    let html = parts
        .headers
        .get(CONTENT_TYPE)
        .is_some_and(|value| value.as_bytes().starts_with(b"text/html"));
    if !html || parts.headers.contains_key(CONTENT_ENCODING) {
        return Ok(Response::from_http(http::Response::from_parts(parts, body)));
    }
    let html = String::from_utf8(to_bytes(body, usize::MAX).await?.into())?;
    // The handler may have rendered content and then answered with something else.
    if !html.contains("$rsc") {
        return Ok(Response::from_http(http::Response::from_parts(
            parts,
            Body::from(html),
        )));
    }
    // Node writes scripts too. It has put the id of the content where the nonce goes.
    let nonce = laravel::view::csp_nonce();
    let script = script_tag(nonce.as_deref());
    let place = format!(" nonce=\"{id}\"");
    let attribute = nonce_attribute(nonce.as_deref());
    let mark = node::mark(id);
    let goes_on = html.contains(&mark);
    let html = if goes_on {
        html.replacen(&mark, "", 1).replace(&place, &attribute)
    } else {
        html
    };
    let (page, end) = html.split_at(html.rfind("</body>").unwrap_or(html.len()));

    let page = scripts_last(page);
    let end = end.to_owned();
    let (send, copy) = mpsc::unbounded_channel();
    let mut send = goes_on.then_some(send);
    let rows = labelled(streams).map(Some).chain(stream::iter([None]));
    let rows = rows.map(move |row| {
        // The last one: closing the channel tells Node that nothing more comes.
        let Some(row) = row else {
            send = None;
            return String::new();
        };
        if let Some(send) = &send {
            let _ = send.send(row.clone());
        }
        // A row may hold `</script>` or `<!--`.
        let row = row.replace('<', "\\u003c");
        format!("{script}(self.__rsc=self.__rsc||[]).push({row})</script>")
    });
    let slow_parts = if goes_on {
        let html = node::html(id.to_owned(), copy);
        let html = html.map(move |html| html.replace(&place, &attribute));
        stream::select(rows, html).left_stream()
    } else {
        rows.right_stream()
    };
    let chunks = stream::iter([page])
        .chain(slow_parts)
        .chain(stream::iter([end]))
        .filter(|chunk| std::future::ready(!chunk.is_empty()));

    stays_open(&mut parts.headers);
    Ok(streamed(parts, chunks))
}

/// The document of a page that will be stored. Node has put the id of the content where the
/// nonce goes.
pub(crate) async fn without_id(response: Response, id: &str) -> laravel::Result<Response> {
    let (mut parts, body) = response.into_http().into_parts();
    let html = String::from_utf8(to_bytes(body, usize::MAX).await?.into())?;
    let nonce = laravel::view::csp_nonce();
    let html = html
        .replace(
            &format!(" nonce=\"{id}\""),
            &nonce_attribute(nonce.as_deref()),
        )
        .replace(&node::mark(id), "");
    parts.headers.remove(CONTENT_LENGTH);
    Ok(Response::from_http(http::Response::from_parts(
        parts,
        Body::from(html),
    )))
}

/// A visit: the page as Inertia made it, then the rows of its slow parts, one JSON
/// line each. `id` is the one that the page's open content has.
pub(crate) async fn after_page(
    response: Response,
    streams: Vec<(u32, Rows)>,
    id: &str,
) -> laravel::Result<Response> {
    let (mut parts, body) = response.into_http().into_parts();
    // Not a page: a redirect, an error, or a notice that the assets changed.
    if !parts.headers.contains_key("x-inertia") {
        return Ok(Response::from_http(http::Response::from_parts(parts, body)));
    }
    let page = to_bytes(body, usize::MAX).await?;
    let named = named(&page, streams)?;
    let first = format!("{}\n", std::str::from_utf8(&page)?);
    lines_follow(&mut parts.headers);
    parts
        .headers
        .insert("x-rsc-content", HeaderValue::from_str(id)?);
    let rows = labelled(named).map(|row| row + "\n");
    Ok(streamed(parts, stream::iter([first]).chain(rows)))
}

/// Stream request: the rows alone, one JSON line each, labelled with the name
/// of the prop. The numbers are of no use here: Inertia prepares props at the
/// same time, so they can differ from those of the request before.
pub(crate) async fn instead_of_json(
    response: Response,
    streams: Vec<(u32, Rows)>,
    build: &'static str,
) -> laravel::Result<Response> {
    let (mut parts, body) = response.into_http().into_parts();
    // Not a page: a redirect, an error, or a notice that the assets changed.
    if parts.headers.remove("x-inertia").is_none() {
        return Ok(Response::from_http(http::Response::from_parts(parts, body)));
    }
    let named = named(&to_bytes(body, usize::MAX).await?, streams)?;

    parts
        .headers
        .insert("x-rsc-build", HeaderValue::from_static(build));
    lines_follow(&mut parts.headers);
    Ok(streamed(parts, labelled(named).map(|row| row + "\n")))
}

/// The answer to an action, with nothing after it.
pub(crate) fn answer(head: Json) -> Response {
    let (mut parts, ()) = http::Response::new(()).into_parts();
    lines_follow(&mut parts.headers);
    parts.headers.insert(ACTION, HeaderValue::from_static("1"));
    streamed(parts, stream::iter([format!("{head}\n")]))
}

/// The answer to an action, then the page as Inertia made it, then its slow parts:
/// one JSON line each. `id` is the one that the page's open content has.
pub(crate) async fn with_page(
    response: Response,
    result: Json,
    id: String,
    streams: Vec<(u32, Rows)>,
) -> laravel::Result<Response> {
    let (mut parts, body) = response.into_http().into_parts();
    // Not a page: a redirect, an error, or a notice that the assets changed. The
    // browser asks for the page itself, and then does what Inertia always does.
    if parts.headers.remove("x-inertia").is_none() {
        let mut answer = answer(json!({ "result": result, "page": false }));
        for cookie in parts.headers.get_all(SET_COOKIE) {
            answer.headers_mut().append(SET_COOKIE, cookie.clone());
        }
        return Ok(answer);
    }
    let page = to_bytes(body, usize::MAX).await?;
    let mut head = json!({ "result": result, "page": true });
    if !streams.is_empty() {
        head["content"] = id.into();
    }
    let named = named(&page, streams)?;
    let first = format!("{head}\n{}\n", std::str::from_utf8(&page)?);

    parts.status = http::StatusCode::OK;
    lines_follow(&mut parts.headers);
    parts.headers.insert(ACTION, HeaderValue::from_static("1"));
    let rows = labelled(named).map(|row| row + "\n");
    Ok(streamed(parts, stream::iter([first]).chain(rows)))
}

/// Tells the browser that the answer is an action's, and not some page.
const ACTION: &str = "x-rsc-action";

/// Rows by the name of the prop that they belong to in `page`.
fn named(page: &[u8], streams: Vec<(u32, Rows)>) -> laravel::Result<Vec<(String, Rows)>> {
    let page: PageProps = serde_json::from_slice(page)?;
    let named = streams.into_iter().filter_map(|(number, rows)| {
        // Content in two props is one value; the first name will do for both.
        let name = page.props.iter().find(|(_, value)| {
            value.get("$rsc").is_some() && value["open"].as_u64() == Some(number.into())
        })?;
        Some((name.0.clone(), rows))
    });
    Ok(named.collect())
}

fn lines_follow(headers: &mut HeaderMap) {
    stays_open(headers);
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/x-ndjson; charset=utf-8"),
    );
}

#[derive(Deserialize)]
struct PageProps {
    props: serde_json::Map<String, serde_json::Value>,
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
    format!("<script{}>", nonce_attribute(nonce))
}

/// With a space before it, or nothing.
pub(crate) fn nonce_attribute(nonce: Option<&str>) -> String {
    nonce.map_or_else(String::new, |nonce| {
        let nonce = nonce.replace('&', "&amp;").replace('"', "&quot;");
        format!(" nonce=\"{nonce}\"")
    })
}

/// A module script waits for the end of the document, which now comes after the
/// last slow part. `async` lifts that, but the script must still find the page
/// around it, so the module scripts also move to the end of the page.
///
/// Only what the app's view wrote is touched, not what is in Inertia's element.
fn scripts_last(html: &str) -> String {
    let data = html.find("data-page=").unwrap_or(html.len());
    let head = html[..data].rfind('<').unwrap_or(data);
    let foot = html[head..].rfind("</div>").map_or(head, |at| head + at);

    let mut page = String::with_capacity(html.len() + 256);
    let mut scripts = Vec::new();
    take_modules(&html[..head], &mut page, &mut scripts);
    page.push_str(&html[head..foot]);
    take_modules(&html[foot..], &mut page, &mut scripts);

    if let [(attributes, code)] = scripts[..] {
        return format!("{page}<script async{attributes}>{code}</script>");
    }
    for (at, (attributes, code)) in scripts.iter().enumerate() {
        page.push_str(&in_turn(at, attributes, code));
    }
    page
}

/// Copy `html` to `page`, except the module scripts: their attributes and code
/// go to `scripts`.
fn take_modules<'a>(mut html: &'a str, page: &mut String, scripts: &mut Vec<(&'a str, &'a str)>) {
    const END: &str = "</script>";
    while let Some(start) = html
        .find("<script")
        .into_iter()
        .chain(html.find("<!--"))
        .min()
    {
        page.push_str(&html[..start]);
        html = &html[start..];
        let end = if html.starts_with("<!--") { "-->" } else { END };
        let Some(length) = html.find(end).map(|at| at + end.len()) else {
            break;
        };
        let (element, rest) = html.split_at(length);
        html = rest;
        let script = element
            .strip_prefix("<script")
            .and_then(|script| script.strip_suffix(END)?.split_once('>'))
            .filter(|(attributes, _)| {
                let kind = attribute(attributes, "type");
                kind.is_some_and(|(_, value, _)| value == "module")
            });
        match script {
            Some(script) => scripts.push(script),
            None => page.push_str(element),
        }
    }
    page.push_str(html);
}

/// `async` gives up the order between scripts, and Vite's dev server depends on
/// it: React's refresh preamble must run before the app. So each script waits
/// for the one before, or, if that one failed, for the end of the document.
fn in_turn(at: usize, attributes: &str, code: &str) -> String {
    let wait = match at {
        0 => String::new(),
        _ => format!(
            "while((self.__rsc_ran|0)<{at}&&document.readyState==='loading')\
             await new Promise(r=>setTimeout(r));"
        ),
    };
    let ran = at + 1;
    match attribute(attributes, "src") {
        // The browser checks `integrity` on the element only.
        Some(_) if attribute(attributes, "integrity").is_some() => {
            format!("<script async{attributes}>{code}</script>")
        }
        Some((before, url, after)) => {
            let url = serde_json::to_string(&url.replace("&amp;", "&"))
                .expect("strings serialize")
                .replace('<', "\\u003c");
            format!(
                "<script async{before}{after}>{wait}await import({url})\
                 \n;self.__rsc_ran={ran}</script>"
            )
        }
        None => {
            format!("<script async{attributes}>{wait}{code}\n;self.__rsc_ran={ran}</script>")
        }
    }
}

/// The text before ` name="value"`, the value, and the text after it.
fn attribute<'a>(attributes: &'a str, name: &str) -> Option<(&'a str, &'a str, &'a str)> {
    ['"', '\''].into_iter().find_map(|quote| {
        let (before, rest) = attributes.split_once(&format!(" {name}={quote}"))?;
        let (value, after) = rest.split_once(quote)?;
        Some((before, value, after))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const INERTIA: &str = r#"<script data-page="app" type="application/json">{}</script>"#;

    #[test]
    fn the_app_script_comes_last_and_starts_early() {
        let html = format!(
            r#"<head><script type="module" src="/a.js"></script><script src="/b.js"></script></head>{INERTIA}<div id="app"><p></p></div>"#
        );
        assert_eq!(
            scripts_last(&html),
            format!(
                r#"<head><script src="/b.js"></script></head>{INERTIA}<div id="app"><p></p></div><script async type="module" src="/a.js"></script>"#
            )
        );
    }

    #[test]
    fn attributes_can_be_in_any_order() {
        let html = format!(r#"<script src="/a.js" type='module'></script>{INERTIA}<div></div>"#);
        assert!(
            scripts_last(&html).ends_with(r#"<script async src="/a.js" type='module'></script>"#)
        );
    }

    #[test]
    fn comments_and_the_content_itself_are_left_alone() {
        let html = format!(
            r#"<!-- <script type="module" src="/old.js"></script> -->{INERTIA}<div id="app"><script type="module">1</script></div>"#
        );
        assert_eq!(scripts_last(&html), html);
    }

    #[test]
    fn several_scripts_keep_their_order() {
        let html = format!(
            r#"<script type="module" nonce="n">one</script><script type="module" src="/two.js" nonce="n"></script>{INERTIA}<div></div>"#
        );
        let out = scripts_last(&html);
        let scripts = &out[out.find("</div>").unwrap() + 6..];
        assert_eq!(
            scripts,
            concat!(
                r#"<script async type="module" nonce="n">one"#,
                "\n;self.__rsc_ran=1</script>",
                r#"<script async type="module" nonce="n">"#,
                "while((self.__rsc_ran|0)<1&&document.readyState==='loading')await new Promise(r=>setTimeout(r));",
                r#"await import("/two.js")"#,
                "\n;self.__rsc_ran=2</script>",
            )
        );
    }

    #[test]
    fn a_nonce_cannot_leave_its_attribute() {
        assert_eq!(script_tag(Some("a\"b")), "<script nonce=\"a&quot;b\">");
    }
}
