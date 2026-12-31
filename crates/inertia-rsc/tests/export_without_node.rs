//! Pages for a host are not written without their HTML. In a file of its own: that Node is gone is noticed once in each
//! process.
use inertia_rsc::rust_rsc::el;
use inertia_rsc::{export_pages, stored_page, Rsc, RscMiddleware, StoredPages};
use laravel::inertia::{self, props, Page};
use laravel::testing::prelude::*;
use laravel::Result;

struct Shared;

impl inertia::Middleware for Shared {
    fn root_view(&self, page: &inertia::RootPage<'_>) -> Result<laravel::view::Html> {
        Ok(page.body())
    }
}

#[stored_page]
async fn page(rsc: Rsc) -> Result<Page> {
    let content = rsc.render(el("p", (), "whole")).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
            ("CACHE_STORE", "memory"),
            ("INERTIA_SSR", "true"),
        ])
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/", page);
            });
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.prepend(StoredPages);
                web.append(RscMiddleware::new("test", ""));
                web.append(inertia_rsc::inertia_middleware(Shared));
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn a_page_without_html_does_not_become_a_file(app: Application) {
    let folder = std::env::temp_dir().join(format!("rsc-without-node-{}", std::process::id()));
    let error = export_pages(&app, &folder, &[]).await.unwrap_err();
    let error = error.to_string();
    assert!(
        error.contains("the page / was not written") && error.contains("does not answer"),
        "{error}"
    );
    assert!(!folder.exists());
}
