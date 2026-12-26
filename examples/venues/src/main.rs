//! The wedding venues example: an Inertia page whose content is a server
//! component written in `resources/rsx/pages.rsx`.
mod data;
#[cfg(test)]
mod handwritten;
#[cfg(test)]
mod tests;
inertia_rsc::rsx_mod!(pages);
inertia_rsc::rsx_mod!(compare);

use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};

use inertia_rsc::Rsc;
use laravel::axum::extract::Query;
use laravel::foundation::ApplicationBuilder;
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;

struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {}

#[derive(serde::Deserialize)]
struct Search {
    #[serde(default)]
    q: String,
}

async fn venues(rsc: Rsc, Query(search): Query<Search>) -> laravel::Result<Page> {
    let content = rsc.render(pages::venues_page(&search.q)).await?;
    Ok(inertia::render(
        "Venues",
        props! { query => search.q, content => content },
    ))
}

/// Two streaming props, on a page whose Content-Security-Policy allows no
/// inline script without this request's nonce.
async fn compare_venues(rsc: Rsc) -> laravel::Result<Page> {
    static VERSION: AtomicU64 = AtomicU64::new(1);
    let version = VERSION.fetch_add(1, Ordering::Relaxed);
    let nonce = laravel::str::random(24);
    laravel::view::use_csp_nonce(&nonce);

    let venue = |id| compare::venue(data::find(id).expect("a venue in the data"), version);
    let left = rsc.render(venue(1)).await?;
    let right = rsc.render(venue(2)).await?;
    // React's development build needs `eval`.
    let development = !laravel::view::vite_react_refresh().as_str().is_empty();
    let eval = if development { " 'unsafe-eval'" } else { "" };
    let policy = format!("script-src 'nonce-{nonce}' 'strict-dynamic'{eval}; object-src 'none'");
    Ok(
        inertia::render("Compare", props! { left => left, right => right })
            .with_header("Content-Security-Policy", policy),
    )
}

fn web(route: &mut Router) {
    route.get("/", venues);
    route.get("/compare", compare_venues);
    #[cfg(test)]
    tests::routes(route);
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(web);
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia_rsc::middleware!());
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

fn main() -> ExitCode {
    configure().run()
}
