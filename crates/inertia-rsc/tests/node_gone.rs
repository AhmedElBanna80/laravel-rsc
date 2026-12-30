//! Nobody listens at the other address of Node. In a file of its own: it is noticed once in each process.
use std::sync::{Arc, LazyLock, Mutex};

use inertia_rsc::rust_rsc::el;
use inertia_rsc::{on_request_error, FindCalls, Rsc, RscMiddleware};
use laravel::inertia::{self, props, Page};
use laravel::testing::prelude::*;
use laravel::Result;

/// An address of this computer that does not look like one: 127.0.0.1 as one number. The port was free a moment ago.
static URL: LazyLock<String> = LazyLock::new(|| {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    format!("http://2130706433:{port}")
});

struct Shared;

impl inertia::Middleware for Shared {
    fn root_view(&self, page: &inertia::RootPage<'_>) -> Result<laravel::view::Html> {
        Ok(page.body())
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        inertia_rsc::node_at(config, URL.as_str())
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
                route.get("/", page);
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
async fn the_report_says_where_node_was_expected(app: Application) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let hears = heard.clone();
    on_request_error(move |error, _| hears.lock().unwrap().push(error.to_string()));
    for _ in 0..2 {
        let response = app.get("/").await;
        response.assert_ok();
        assert!(response.text().contains("whole"));
    }
    let heard = heard.lock().unwrap();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].contains(URL.as_str()), "{heard:?}");
}
