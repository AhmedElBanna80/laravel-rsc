//! The documentation of this library, made with it. The texts are the README and the guides in `docs`.
mod chapters;
mod export;
mod search;
inertia_rsc::rsx_mod!(site);
#[cfg(test)]
mod tests;

use std::process::ExitCode;

use inertia_rsc::{stored_page, RobotsTxt, Rsc, Sitemap};
use laravel::axum::extract::Query;
use laravel::foundation::ApplicationBuilder;
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;

use chapters::CHAPTERS;

struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {}

/// The same for everyone, so it is made once.
#[stored_page(static, paths = addresses)]
async fn chapter(rsc: Rsc, request: Request) -> laravel::Result<Page> {
    let slug = request.path().trim_matches('/').to_owned();
    let at = CHAPTERS.iter().position(|chapter| chapter.slug == slug);
    let Some(at) = at else {
        return Err(laravel::abort(404));
    };
    let content = rsc.render(site::chapter(at)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn addresses() -> laravel::Result<Vec<String>> {
    Ok(CHAPTERS.iter().map(chapters::Chapter::address).collect())
}

#[derive(serde::Deserialize)]
struct Question {
    #[serde(default)]
    q: String,
}

async fn find(rsc: Rsc, Query(Question { q }): Query<Question>) -> laravel::Result<Page> {
    let content = rsc.render(site::results(&q, &search::find(&q))).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn sitemap() -> Sitemap {
    CHAPTERS.iter().fold(Sitemap::new(), |sitemap, chapter| {
        sitemap.url(chapter.address())
    })
}

async fn robots() -> RobotsTxt {
    RobotsTxt::new()
        .disallow("*", "/search")
        .sitemap("/sitemap.xml")
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/", chapter);
                route.get("/search", find);
                route.get("/{chapter}", chapter);
            });
            // Files have no session.
            routing.routes(|route| {
                route.get("/sitemap.xml", sitemap);
                route.get("/robots.txt", robots);
            });
        })
        // Laravel finds the commands of a crate with the name `app` itself.
        .with_commands(|commands, _| {
            commands.discover(env!("CARGO_CRATE_NAME"));
        })
        .with_middleware(|middleware, _| {
            inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
        })
}

fn main() -> ExitCode {
    configure().run()
}
