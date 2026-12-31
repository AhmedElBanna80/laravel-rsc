//! Pages for a host while Node runs: one that it cannot make is an error, one that is meant to have no HTML is not. In a
//! file of its own: the address of Node is one for each process.
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use inertia_rsc::rust_rsc::el;
use inertia_rsc::{export_pages, stored_page, Rsc, RscMiddleware, StoredPages};
use laravel::axum::{self, http::StatusCode, routing};
use laravel::inertia::{self, props, Page};
use laravel::testing::prelude::*;
use laravel::Result;
use serde_json::{json, Value};

/// Where the stand-in for Node listens. Known before the app starts, because the app is told.
static LISTENER: LazyLock<std::net::TcpListener> =
    LazyLock::new(|| std::net::TcpListener::bind("127.0.0.1:0").unwrap());
static FAILS: Mutex<Option<(&str, Failure)>> = Mutex::new(None);
static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[derive(Clone, Copy)]
enum Failure {
    /// The page threw an error.
    Error,
    /// It takes longer than Inertia waits.
    Late,
}

struct Shared;

impl inertia::Middleware for Shared {
    fn root_view(&self, page: &inertia::RootPage<'_>) -> Result<laravel::view::Html> {
        Ok(page.body())
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        // As one number: an address of this computer is not asked without a bundle here.
        let port = LISTENER.local_addr().unwrap().port();
        inertia_rsc::node_at(config, format!("http://2130706433:{port}"))
    }
}

#[stored_page]
async fn page(rsc: Rsc) -> Result<Page> {
    let content = rsc.render(el("p", (), "whole")).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

#[stored_page]
async fn browser_only(rsc: Rsc) -> Result<Page> {
    let content = rsc.render(el("p", (), "whole")).await?;
    Ok(inertia::render("Map", props! { content => content }).without_ssr())
}

/// What `js/src/server.tsx` does, without React.
async fn render(axum::Json(page): axum::Json<Value>) -> (StatusCode, axum::Json<Value>) {
    ASKED.lock().unwrap().push(page["component"].to_string());
    let failure = FAILS
        .lock()
        .unwrap()
        .filter(|(name, _)| page["component"] == *name);
    let failure = failure.map(|(_, failure)| failure);
    match failure {
        Some(Failure::Error) => {
            let error = json!({ "error": "no window here", "type": "browser-api" });
            return (StatusCode::INTERNAL_SERVER_ERROR, axum::Json(error));
        }
        Some(Failure::Late) => tokio::time::sleep(Duration::from_secs(7)).await,
        None => {}
    }
    let body = "<div data-server-rendered=\"true\" data-page=\"app\"><p>from Node</p></div>";
    (
        StatusCode::OK,
        axum::Json(json!({ "head": [], "body": body })),
    )
}

fn app() -> Application {
    let folder = std::env::temp_dir().join(format!("rsc-with-node-app-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    Application::configure()
        .for_testing(folder)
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
                route.get("/map", browser_only);
                route.get("/plain", async || inertia::render("Plain", props! {}));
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
async fn a_page_that_node_cannot_make_is_an_error(app: Application) {
    let node = axum::Router::new()
        .route("/render", routing::post(render))
        .route("/health", routing::get(async || "OK"));
    LISTENER.set_nonblocking(true).unwrap();
    let listener = LISTENER.try_clone().unwrap();
    let listener = tokio::net::TcpListener::from_std(listener).unwrap();
    let serving = tokio::spawn(async move { axum::serve(listener, node).await });

    let folder = std::env::temp_dir().join(format!("rsc-with-node-{}", std::process::id()));
    let fails = async |name, failure, others: &[&str]| {
        *FAILS.lock().unwrap() = Some((name, failure));
        let error = export_pages(&app, &folder, others).await.unwrap_err();
        assert!(!folder.exists());
        error.to_string()
    };
    let error = fails("Show", Failure::Error, &[]).await;
    assert!(
        error.contains("the page / was not written") && error.contains("HTML: no window here. "),
        "{error}"
    );
    let error = fails("Show", Failure::Late, &[]).await;
    assert!(
        error.contains("the page / was not written") && error.contains("could not make its HTML"),
        "{error}"
    );

    // One without server content too.
    let error = fails("Plain", Failure::Error, &["/plain"]).await;
    assert!(error.contains("the page /plain was not"), "{error}");

    *FAILS.lock().unwrap() = None;
    ASKED.lock().unwrap().clear();
    let mut written = export_pages(&app, &folder, &[]).await.unwrap();
    written.sort();
    assert_eq!(written, ["/", "/map"]);
    assert_eq!(*ASKED.lock().unwrap(), ["\"Show\""]);
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    assert!(read("index.html").contains("<p>from Node</p>"));
    let map = read("map.html");
    assert!(map.contains("data-page=") && !map.contains("data-server-rendered"));
    std::fs::remove_dir_all(&folder).unwrap();
    serving.abort();
}
