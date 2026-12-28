//! Slow parts as HTML. Inertia's Node process has rendered the page with its
//! fallbacks, and keeps React's stream open. It gets each row as it becomes ready,
//! and gives the HTML that React makes of it.
//!
//! Inertia's own server in Node takes one request and gives one answer, so there are
//! two kinds of requests, to the address that Inertia uses as well: one brings rows,
//! the other waits for HTML. `js/src/server.tsx` answers both. Whatever goes wrong
//! here, the browser has the rows too, and draws the slow parts itself.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use futures_util::stream::{self, Stream, StreamExt};
use laravel::http::client;
use laravel::time::ToSpan;
use serde::Deserialize;
use serde_json::{json, value::RawValue, Value as Json};
use tokio::sync::mpsc::UnboundedReceiver;

/// A rendered page, as Vite's dev server allows nothing else.
#[derive(Deserialize)]
struct Answer {
    /// Holds [`DONE`] when no more HTML will come.
    head: Vec<String>,
    body: String,
}

const DONE: &str = "done";

/// What Node adds to the HTML of a page when it can go on with it.
/// Node leaves it in a page that will be stored: it has rendered this one.
pub(crate) const STORED: &str = "<!--rsc-html:stored-->";

pub(crate) fn mark(id: &str) -> String {
    format!("<!--rsc-html:{id}-->")
}

/// The HTML for `rows`, which are JSON, in pieces as React finishes them.
pub(crate) fn html(
    id: String,
    rows: UnboundedReceiver<String>,
) -> impl Stream<Item = String> + Send {
    let url = address();
    let stopped = Arc::new(AtomicBool::new(false));
    let bring = bring(url.clone(), id.clone(), rows, stopped.clone());
    let fetch = stream::unfold(false, move |done| {
        let (url, id, stopped) = (url.clone(), id.clone(), stopped.clone());
        async move {
            if done || stopped.load(Ordering::Relaxed) {
                return None;
            }
            let answer = ask(&url, json!({ "id": id, "wait": true })).await?;
            let done = answer.head.iter().any(|line| line == DONE);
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
        if ask(&url, message).await.is_none() {
            stopped.store(true, Ordering::Relaxed);
            return;
        }
    }
}

async fn ask(url: &str, message: Json) -> Option<Answer> {
    // The rest makes it look like a page to Inertia's server, for its error messages.
    let page = json!({ "component": "slow parts", "props": {}, "url": "", "$rsc": message });
    // Node answers a request that waits after ten seconds at most.
    let response = client::post(url).timeout(20.seconds()).json(page).await;
    match response {
        Ok(response) if response.successful() => response.json().ok(),
        _ => None,
    }
}

/// Where Inertia's gateway sends pages, as Laravel sets it up.
fn address() -> String {
    let hot = laravel::config().app.public_path("hot");
    match std::fs::read_to_string(hot) {
        Ok(server) => format!("{}/__inertia_ssr", server.trim().trim_end_matches('/')),
        Err(_) => "http://127.0.0.1:13714/render".to_owned(),
    }
}
