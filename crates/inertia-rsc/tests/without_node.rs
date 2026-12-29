//! An app whose Node process does not run. In a file of its own: it is noticed once in each process.
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

use inertia_rsc::rust_rsc::el;
use inertia_rsc::{on_request_error, FindCalls, Rsc, RscMiddleware};
use laravel::inertia::{self, props, Page};
use laravel::testing::prelude::*;
use laravel::Result;

struct Shared;

impl inertia::Middleware for Shared {
    fn root_view(&self, page: &inertia::RootPage<'_>) -> Result<laravel::view::Html> {
        Ok(page.body())
    }
}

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
            ("INERTIA_SSR", "true"),
        ])
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/pages/{page}", page);
            });
        })
        .with_middleware(|middleware, _| {
            middleware.append(FindCalls);
            middleware.web(|web| {
                web.append(RscMiddleware::new("test", ""));
                web.append(inertia_rsc::inertia_middleware(Shared));
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn the_app_hears_of_it_once(app: Application) {
    if TcpStream::connect("127.0.0.1:13714").is_ok() {
        println!("Not tested: a Node process runs on this computer.");
        return;
    }
    let heard = Arc::new(Mutex::new(Vec::new()));
    let hears = heard.clone();
    on_request_error(move |error, at| {
        let text = format!("{} {} {:?}", at.kind, at.url, at.route);
        assert!(error.to_string().contains("npm run ssr"));
        hears.lock().unwrap().push(text);
    });
    for number in 1..4 {
        let response = app.get(format!("/pages/{number}")).await;
        response.assert_ok();
        assert!(response.text().contains("whole"));
    }
    let heard = heard.lock().unwrap();
    assert_eq!(*heard, ["first html /pages/1 Some(\"/pages/{page}\")"]);
}
