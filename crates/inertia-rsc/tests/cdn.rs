//! A CDN hears what has changed: `on_expire`.
use std::sync::Mutex;

use inertia_rsc::{
    cache_tag, cached, on_expire, revalidate_path, revalidate_tag, stored_page, update_tag,
    CacheLife, Rsc, RscMiddleware, StoredPages,
};
use laravel::inertia::{self, props, Page};
use laravel::testing::prelude::*;
use laravel::Result;

static HEARD: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

struct Shared;
impl inertia::Middleware for Shared {
    fn root_view(&self, page: &inertia::RootPage<'_>) -> Result<laravel::view::Html> {
        Ok(page.body())
    }
}

#[stored_page(cdn)]
async fn photo(rsc: Rsc, Params(photo): Params<String>) -> Result<Page> {
    cache_tag(format!("photo {photo}"));
    let likes = cached("likes", ["likes, all"], CacheLife::MINUTES, async || Ok(3));
    let content = rsc.render(format!("{} likes", likes.await?)).await?;
    Ok(inertia::render("Photo", props! { content => content }))
}

#[stored_page]
async fn ours(rsc: Rsc) -> Result<Page> {
    let content = rsc.render("only here").await?;
    Ok(inertia::render("Photo", props! { content => content }))
}

fn app() -> Application {
    on_expire("Cache-Tag", |tags| async move {
        HEARD.lock().unwrap().push(tags);
        Err(laravel::Error::msg("the CDN is down"))
    });
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
        ])
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/photos/{photo}", photo);
                route.get("/ours", ours);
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
async fn a_cdn_hears_of_what_its_pages_are_made_of(app: Application) {
    let tags =
        "inertia-rsc:path:/photos/1,inertia-rsc:path:/photos/{photo},likes%2C%20all,photo%201";
    for how in ["made", "hit"] {
        app.get("/photos/1")
            .await
            .assert_ok()
            .assert_header("x-rsc-stored", how)
            .assert_header("cache-tag", tags);
    }
    // The CDN does not keep these.
    app.get("/ours").await.assert_header_missing("cache-tag");
    app.get("/photos/1?a=1")
        .await
        .assert_header_missing("cache-tag");

    // What it hears is what the header says. That it is down does not stop the action.
    app.scope(async || {
        update_tag("likes, all").await?;
        revalidate_tag("photo 1").await?;
        revalidate_path("/photos/1").await?;
        revalidate_path("/photos/{photo}").await
    })
    .await
    .unwrap();
    let mut heard = HEARD.lock().unwrap().concat();
    heard.sort();
    assert_eq!(heard.join(","), tags);
}
