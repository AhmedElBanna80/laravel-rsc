//! The wedding venues example: an Inertia page whose content is a server
//! component written in `resources/rsx/pages.rsx`.
mod data;
#[cfg(test)]
mod handwritten;
#[cfg(test)]
mod tests;
inertia_rsc::rsx_mod!(pages);

use std::process::ExitCode;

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

fn web(route: &mut Router) {
    route.get("/", venues);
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
