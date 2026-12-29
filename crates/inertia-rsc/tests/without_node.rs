//! An app whose code for Node was never built. In a file of its own: it is noticed once in each process.
use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use futures_util::stream;
use inertia_rsc::rust_rsc::el;
use inertia_rsc::{on_request_error, FindCalls, Rsc, RscMiddleware};
use laravel::axum::body::{Body, HttpBody};
use laravel::axum::http;
use laravel::http::{Next, Request, Response};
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

/// HTML of the app's own, which it sends little by little.
async fn report() -> Response {
    let pieces = stream::iter(["<p>first", "second"].map(Ok::<_, Infallible>));
    let response = http::Response::builder().header("content-type", "text/html");
    let response = response.body(Body::from_stream(pieces));
    Response::from_http(response.expect("it is one"))
}

/// Around everything of the library: says whether the answer still arrives in pieces.
#[derive(Debug, Clone)]
struct Outside;

impl laravel::http::Middleware for Outside {
    async fn handle(&self, request: Request, next: Next) -> Result<Response> {
        let (mut parts, body) = next.run(request).await.into_http().into_parts();
        if body.size_hint().exact().is_none() {
            let value = http::HeaderValue::from_static("yes");
            parts.headers.insert("x-in-pieces", value);
        }
        let response = http::Response::from_parts(parts, body);
        Ok(Response::from_http(response))
    }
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
                route.get("/report", report);
            });
        })
        .with_middleware(|middleware, _| {
            middleware.append(FindCalls);
            middleware.append(Outside);
            middleware.web(|web| {
                web.append(RscMiddleware::new("test", ""));
                web.append(inertia_rsc::inertia_middleware(Shared));
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn the_app_hears_of_it_once(app: Application) {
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

#[laravel::test(app = app)]
async fn what_the_app_streams_itself_does_not_wait_for_its_end(app: Application) {
    let response = app.get("/report").await;
    response.assert_ok();
    response.assert_header("x-in-pieces", "yes");
}
