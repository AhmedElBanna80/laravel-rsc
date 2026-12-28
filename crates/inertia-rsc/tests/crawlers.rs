//! The app's own list of crawlers. In a file of its own, because the list is for the whole process.
use inertia_rsc::rust_rsc::{el, suspense};
use inertia_rsc::{FindCalls, Rsc, RscMiddleware};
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
    let slow = suspense("waiting", async {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        el("p", (), "slow part")
    });
    let content = rsc.render(slow).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([(
            "APP_KEY",
            "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        )])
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

/// Is the page whole, or does the slow part follow in a script?
async fn gets_all(app: &Application, agent: &str) -> bool {
    let page = app.get("/").header("User-Agent", agent).await.text();
    assert!(page.contains("slow part"), "{page}");
    !page.contains("__rsc")
}

#[laravel::test(app = app)]
async fn the_apps_list_takes_the_place_of_ours(app: Application) {
    assert!(gets_all(&app, "Mozilla/5.0 (compatible; Googlebot/2.1)").await);
    assert!(!gets_all(&app, "ExampleReader/3").await);
    inertia_rsc::set_crawlers(["examplereader"]);
    assert!(gets_all(&app, "ExampleReader/3").await);
    assert!(!gets_all(&app, "Googlebot/2.1").await);
    inertia_rsc::set_crawlers(inertia_rsc::CRAWLERS.into_iter().chain(["ExampleReader"]));
    assert!(gets_all(&app, "ExampleReader/3").await && gets_all(&app, "Googlebot/2.1").await);
}
