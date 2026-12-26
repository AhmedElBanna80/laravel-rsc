inertia_rsc::rsx_mod!(pages);

use std::process::ExitCode;

use inertia_rsc::Rsc;
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;

struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {}

async fn show(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(pages::venue_page("Kasteel")).await?;
    Ok(inertia::render("Venue", props! { content => content }))
}

fn main() -> ExitCode {
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/", show);
            });
        })
        .with_middleware(|middleware, _| {
            inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
        })
        .run()
}
