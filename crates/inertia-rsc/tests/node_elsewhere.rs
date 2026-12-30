//! Inertia's Node process at another address. In a file of its own: it is noticed once in each process.
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use inertia_rsc::rust_rsc::{el, suspense};
use inertia_rsc::{on_request_error, FindCalls, Rsc, RscMiddleware};
use laravel::axum::{self, extract::State, routing};
use laravel::inertia::{self, props, Page};
use laravel::testing::prelude::*;
use laravel::Result;
use serde_json::{json, Value};

/// Where the stand-in for Node listens. Known before the app starts, because the app is told.
static LISTENER: LazyLock<std::net::TcpListener> =
    LazyLock::new(|| std::net::TcpListener::bind("127.0.0.1:0").unwrap());

/// An address of this computer that does not look like one: 127.0.0.1 as one number.
fn url() -> String {
    format!(
        "http://2130706433:{}",
        LISTENER.local_addr().unwrap().port()
    )
}

struct Shared;

impl inertia::Middleware for Shared {
    fn root_view(&self, page: &inertia::RootPage<'_>) -> Result<laravel::view::Html> {
        Ok(page.body())
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        inertia_rsc::node_at(config, url() + "/")
    }
}

async fn page(rsc: Rsc) -> Result<Page> {
    let part = suspense("wait", async {
        tokio::time::sleep(Duration::from_millis(20)).await;
        el("b", (), "slowly")
    });
    let content = rsc.render(part).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

#[derive(Default)]
struct Stand {
    asked: Vec<String>,
    fails: bool,
    /// One of several processes has the page.
    several: bool,
}
type Shares = Arc<Mutex<Stand>>;

/// What `js/src/server.tsx` does, without React.
async fn render(
    State(stand): State<Shares>,
    axum::Json(page): axum::Json<Value>,
) -> axum::Json<Value> {
    let mut stand = stand.lock().unwrap();
    let message = &page["$rsc"];
    if message.is_object() {
        stand.asked.push("slow parts".into());
        let body = if message["rows"].is_array() {
            ""
        } else {
            "<b>from Node</b>"
        };
        return axum::Json(json!({ "head": ["done"], "body": body }));
    }
    stand.asked.push("page".into());
    let id = page["props"]["content"]["id"].as_str().unwrap_or("none");
    // React's script, with the id where the nonce goes.
    let port = if stand.several { ":5123" } else { "" };
    let mark = format!("<script nonce=\"{id}\">react()</script><!--rsc-html:{id}{port}-->");
    let rendered = if stand.fails {
        ""
    } else {
        "data-server-rendered=\"true\""
    };
    axum::Json(
        json!({ "head": [], "body": format!("<div {rendered} data-page=\"app\"></div><script>{page}</script>{mark}") }),
    )
}

async fn health(State(stand): State<Shares>) -> &'static str {
    stand.lock().unwrap().asked.push("health".into());
    "OK"
}

fn app() -> Application {
    let folder = std::env::temp_dir().join(format!("node-elsewhere-{}", std::process::id()));
    // The bundle is where Node is, and not here.
    std::fs::create_dir_all(&folder).unwrap();
    Application::configure()
        .for_testing(folder)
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
async fn all_of_the_library_asks_the_address_that_inertia_was_given(app: Application) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let hears = heard.clone();
    on_request_error(move |error, _| hears.lock().unwrap().push(error.to_string()));

    let stand = Shares::default();
    let node = axum::Router::new()
        .route("/render", routing::post(render))
        .route("/health", routing::get(health))
        .with_state(stand.clone());
    LISTENER.set_nonblocking(true).unwrap();
    let listener = LISTENER.try_clone().unwrap();
    let listener = tokio::net::TcpListener::from_std(listener).unwrap();
    let serving = tokio::spawn(async move { axum::serve(listener, node).await });

    let text = app.get("/").await.text();
    assert!(text.contains("<b>from Node</b>"), "{text}");
    let asked = std::mem::take(&mut stand.lock().unwrap().asked);
    assert_eq!(asked[0], "page");
    assert!(asked.iter().any(|what| what == "slow parts"), "{asked:?}");
    assert!(text.contains("<script>react()</script>"), "{text}");

    // Its own port is not open for this computer. The browser draws the slow parts, and needs React's script for that.
    stand.lock().unwrap().several = true;
    let text = app.get("/").await.text();
    assert!(text.contains("<script>react()</script>"), "{text}");
    assert!(!text.contains("rsc-html:"), "{text}");
    assert!(text.contains("slowly"), "{text}");
    let asked = std::mem::take(&mut stand.lock().unwrap().asked);
    assert_eq!(asked, ["page"]);

    // It is there, and has made no HTML for a reason of its own.
    stand.lock().unwrap().fails = true;
    app.get("/").await.assert_ok();
    assert!(stand.lock().unwrap().asked.contains(&"health".to_owned()));
    assert!(heard.lock().unwrap().is_empty(), "{heard:?}");
    serving.abort();
}
