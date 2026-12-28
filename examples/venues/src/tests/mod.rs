pub mod actions;
mod streaming;

use inertia_rsc::rust_rsc::{el, render_to_string, Node};
use inertia_rsc::Rsc;
use laravel::http::{Next, Request, Response};
use laravel::inertia::{self, props, Page};
use laravel::testing::prelude::*;

fn app(debug: &str) -> Application {
    crate::configure()
        .with_auth(|auth, _| {
            auth.session::<actions::Users>();
        })
        .with_services(|app| {
            app.instance(actions::Users);
        })
        // Its own folder, with a list of built files: the tests need no build, and no `.env`.
        .for_testing(concat!(env!("CARGO_MANIFEST_DIR"), "/src/tests/app"))
        .with_envs([
            ("APP_URL", "http://localhost:8000"),
            ("APP_ENV", "testing"),
            ("APP_DEBUG", debug),
            ("INERTIA_SSR", "false"),
            ("SESSION_DRIVER", "memory"),
        ])
        .create()
}
fn debug_app() -> Application {
    app("true")
}
fn production_app() -> Application {
    app("false")
}

/// Middleware of the app itself, which refuses changes.
pub struct ReadOnly;
impl laravel::http::Middleware for ReadOnly {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if request.header("x-read-only").is_some() && inertia_rsc::is_action(&request) {
            return Err(laravel::abort_with(503, "Nothing can be changed now."));
        }
        Ok(next.run(request).await)
    }
}

pub fn routes(route: &mut Router) {
    route.get("/failing", failing);
    actions::routes(route);
    streaming::routes(route);
}

async fn failing(rsc: Rsc) -> laravel::Result<Page> {
    fn reviews() -> Node {
        panic!("the reviews service is down")
    }
    let content = rsc.render(el("main", (), reviews())).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

/// JSX, and the copy of rust-rsc in `inertia-rsc`, must produce the same bytes as
/// hand-written builders and the original rust-rsc.
#[tokio::test(start_paused = true)] // The delays in data.rs take no time.
async fn same_output_as_handwritten() {
    for query in ["", "brugge", "nothing matches"] {
        let jsx = render_to_string(crate::pages::venues_page(query)).await;
        let hand = rust_rsc::render_to_string(crate::handwritten::venues_page(query)).await;
        assert!(jsx.contains("\"$\""), "{jsx}");
        assert_eq!(jsx, hand, "query {query:?}");
    }
}

#[laravel::test(app = debug_app)]
async fn the_page_carries_server_content(app: Application) {
    app.get("/?q=gent")
        .await
        .assert_ok()
        .assert_see("$rsc")
        .assert_see("Kasteel Ter Hooie");
}

#[laravel::test(app = debug_app)]
async fn a_failure_shows_the_debug_page(app: Application) {
    app.get("/failing")
        .await
        .assert_internal_server_error()
        .assert_see("the reviews service is down");
}

#[laravel::test(app = production_app)]
async fn a_failure_in_production_shows_no_details(app: Application) {
    app.get("/failing")
        .await
        .assert_internal_server_error()
        .assert_dont_see("the reviews service is down");
}
