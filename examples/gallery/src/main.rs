//! A photo gallery, for what a site has around its server components: photos that open over
//! the page, hooks for navigation, scripts, and parts that are not found.
mod actions;
mod data;
inertia_rsc::rsx_mod!(gallery);
inertia_rsc::rsx_mod!(parts);

use std::process::ExitCode;

use inertia_rsc::Rsc;
use laravel::foundation::ApplicationBuilder;
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;

struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {}

async fn photos(rsc: Rsc) -> laravel::Result<Page> {
    let photos = data::photos().clone();
    let content = rsc.render(gallery::photos(&photos)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn photo(rsc: Rsc, Params(id): Params<u32>) -> laravel::Result<Page> {
    let photo = data::photo(id)?;
    let content = if rsc.slot() == Some("modal") {
        rsc.render(gallery::photo_over_page(photo)).await?
    } else {
        rsc.render(gallery::photo(photo)).await?
    };
    Ok(inertia::render("Show", props! { content => content }))
}

async fn tour(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(parts::tour()).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn part(rsc: Rsc, Params(what): Params<String>) -> laravel::Result<Page> {
    let content = rsc.render(parts::part(what)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

/// Without a `<Suspense>`: nothing has been sent when it fails.
async fn at_once(rsc: Rsc, Params(what): Params<String>) -> laravel::Result<Page> {
    let content = rsc.render(parts::at_once(what)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

/// No script runs here without this request's nonce.
async fn scripts(rsc: Rsc) -> laravel::Result<Page> {
    let nonce = laravel::str::random(24);
    laravel::view::use_csp_nonce(&nonce);
    let content = rsc.render(parts::scripts()).await?;
    // React's development build needs `eval`.
    let development = !laravel::view::vite_react_refresh().as_str().is_empty();
    let eval = if development { " 'unsafe-eval'" } else { "" };
    let policy = format!("script-src 'nonce-{nonce}' 'strict-dynamic'{eval}; object-src 'none'");
    Ok(inertia::render("Show", props! { content => content })
        .with_header("Content-Security-Policy", policy))
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/", photos);
                route.get("/photos/{photo}", photo);
                route.get("/tour/{section}/{item}", tour);
                route.get("/parts/{what}", part);
                route.get("/at-once/{what}", at_once);
                route.get("/scripts", scripts);
            });
        })
        .with_middleware(|middleware, _| {
            inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
        })
}

fn main() -> ExitCode {
    configure().run()
}
