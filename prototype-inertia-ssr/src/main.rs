//! PROTOTYPE (throwaway). An Inertia page whose content is a server component
//! written in `app/pages.rsx` and rendered by Rust. See README.md.
mod data;
rust_rsc_jsx::rsx_mod!(pages);
rust_rsc_jsx::rsx_mod!(slow);

use std::process::ExitCode;
use std::time::Duration;

use laravel::axum::extract::Query;
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;
use rust_rsc::{render_to_string_with, Node, RenderOptions};

struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {}

#[derive(serde::Deserialize)]
struct Search {
    #[serde(default)]
    q: String,
}

/// React's development build needs the development form of the output.
fn options() -> RenderOptions {
    RenderOptions::new().dev(std::env::var("RSC_DEV").is_ok())
}

/// The same handler answers the first visit (HTML) and every Inertia visit (JSON).
/// In both cases Rust renders the server component; Node is only asked for HTML.
async fn venues(Query(search): Query<Search>) -> Page {
    let flight = render_to_string_with(pages::venues_page(&search.q), options()).await;

    inertia::render(
        "Venues",
        props! {
            query => search.q,
            content => serde_json::json!({ "flight": flight }),
        },
    )
}

#[derive(serde::Deserialize)]
struct SlowQuery {
    #[serde(default)]
    q: String,
    /// Extra delay for the second request, in milliseconds, to make it easy to watch.
    wait: Option<u64>,
}

/// Two-request loading. The page answers at once with each `<Suspense>` showing
/// its fallback (a client component). The slow parts are an Inertia deferred
/// prop: Inertia's client asks for it right after the page appears, and this
/// handler runs a second time to answer.
async fn slow_venues(Query(params): Query<SlowQuery>) -> Page {
    let query = params.q.clone();
    let wait = Duration::from_millis(params.wait.unwrap_or(1500));

    // First half. The slow work behind each <Suspense> is dropped before it starts.
    let mut first = slow::slow_page(&params.q);
    show_fallbacks(&mut first);
    let first = render_to_string_with(first, options()).await;

    inertia::render(
        "Slow",
        props! {
            query => params.q,
            content => serde_json::json!({ "flight": first }),
            // Second half: the whole page again, this time with the slow parts.
            loaded => inertia::defer(async move || {
                tokio::time::sleep(wait).await;
                let full = render_to_string_with(slow::slow_page(&query), options()).await;
                serde_json::json!({ "flight": full })
            }),
        },
    )
}

/// Put each slow `<Suspense>` boundary's fallback where its content would go,
/// so the tree is complete without running the slow work.
///
/// Only boundaries with async content are changed. rust-rsc also wraps every
/// client component in a boundary of its own, and those must stay as they are.
fn show_fallbacks(node: &mut Node) {
    match node {
        Node::Element(element) => element.children.iter_mut().for_each(show_fallbacks),
        Node::Fragment(nodes) | Node::List(nodes) => nodes.iter_mut().for_each(show_fallbacks),
        Node::Suspense(boundary) => {
            if matches!(boundary.content, Node::Lazy(_)) {
                boundary.content = std::mem::replace(&mut boundary.fallback, Node::Empty);
            }
            show_fallbacks(&mut boundary.content);
        }
        _ => {}
    }
}

fn web(route: &mut Router) {
    route.get("/", venues);
    route.get("/slow", slow_venues);
}

fn main() -> ExitCode {
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(web);
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
        .run()
}
