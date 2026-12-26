//! Laravel Rust serving server components written in JSX (`app/pages.rsx`).
mod data;
#[cfg(test)]
mod handwritten;
rust_rsc_jsx::rsx_mod!(pages);

use std::process::ExitCode;

use laravel::axum::extract::Query;
use laravel::axum::http::{header::ACCEPT, HeaderMap};
use laravel::prelude::*;
use rust_rsc::{render_page, HtmlShell, RenderOptions};

#[derive(serde::Deserialize)]
struct Search {
    #[serde(default)]
    q: String,
}

async fn venues(Query(search): Query<Search>, headers: HeaderMap) -> laravel::axum::response::Response {
    // In a real app, build the shell once from Vite's index.html.
    let shell = HtmlShell::new(
        "<!doctype html><html><head></head><body><div id=\"root\"><!--rust-rsc--></div></body></html>",
    )
    .expect("shell has the marker");
    let accept = headers.get(ACCEPT).and_then(|v| v.to_str().ok());
    let page = render_page(pages::venues_page(&search.q), &shell, accept, RenderOptions::new());
    // Laravel has its own IntoResponse trait, so go through Axum's.
    laravel::axum::response::IntoResponse::into_response(page)
}

fn web(route: &mut Router) {
    route.get("/", venues);
}

fn main() -> ExitCode {
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(web);
        })
        .run()
}

#[cfg(test)]
mod tests {
    use rust_rsc::render_to_string;

    /// JSX must produce the same Flight bytes as the hand-written builders.
    #[tokio::test]
    async fn same_output_as_handwritten() {
        for query in ["", "brugge", "nothing matches"] {
            let jsx = render_to_string(crate::pages::venues_page(query)).await;
            let hand = render_to_string(crate::handwritten::venues_page(query)).await;
            assert!(jsx.contains("\"$\""), "{jsx}");
            assert_eq!(jsx, hand, "query {query:?}");
        }
    }
}
