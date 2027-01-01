//! A photo gallery, for what a site has around its server components: photos that open over
//! the page, hooks for navigation, scripts, and parts that are not found.
mod actions;
mod data;
inertia_rsc::rsx_mod!(gallery);
inertia_rsc::rsx_mod!(guide); // guide.mdx
inertia_rsc::rsx_mod!(parts);
inertia_rsc::rsx_mod!(stories);

use std::process::ExitCode;

use inertia_rsc::{
    cache_life, cache_tag, draft_mode, stored_page, CacheLife, Consent, ImageResponse, Images,
    RobotsTxt, Rsc, Sitemap, SitemapUrl, WebManifest,
};
use laravel::foundation::ApplicationBuilder;
use laravel::http::Response;
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;

struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {}

async fn photos(rsc: Rsc) -> laravel::Result<Page> {
    let photos = data::photos().clone();
    let content = rsc.render(gallery::photos(&photos)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn photo(rsc: Rsc, Params(id): Params<u32>) -> laravel::Result<Page> {
    let photo = data::photo(id)?;
    let content = if rsc.slot() == Some("modal") {
        rsc.render(gallery::photo_over_page(photo)).await?
    } else {
        rsc.render(gallery::photo(photo)).await?
    };
    Ok(inertia::render("Show", props! { content => content }))
}

async fn tour(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(parts::tour()).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn part(rsc: Rsc, Params(what): Params<String>) -> laravel::Result<Page> {
    let content = rsc.render(parts::part(what)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

/// Without a `<Suspense>`: nothing has been sent when it fails.
async fn at_once(rsc: Rsc, Params(what): Params<String>) -> laravel::Result<Page> {
    let content = rsc.render(parts::at_once(what)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

/// With a slow component that has no `<Suspense>` around it: the visitor waits.
async fn waits(rsc: Rsc, Params(how): Params<String>) -> laravel::Result<Page> {
    let rsc = rsc.instant(how != "on-purpose");
    let content = rsc.render(parts::waits()).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn styled(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(parts::styled()).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn outside(rsc: Rsc, consent: Consent) -> laravel::Result<Page> {
    let content = rsc.render(parts::outside(&consent)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn outside_more(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(parts::outside_more()).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

/// No script runs here without this request's nonce.
async fn scripts(rsc: Rsc) -> laravel::Result<Page> {
    let nonce = laravel::str::random(24);
    laravel::view::use_csp_nonce(&nonce);
    let content = rsc.render(parts::scripts()).await?;
    // React's development build needs `eval`.
    let development = !laravel::view::vite_react_refresh().as_str().is_empty();
    let eval = if development { " 'unsafe-eval'" } else { "" };
    let policy = format!("script-src 'nonce-{nonce}' 'strict-dynamic'{eval}; object-src 'none'");
    Ok(inertia::render("Show", props! { content => content })
        .with_header("Content-Security-Policy", policy))
}

async fn pictures(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(gallery::pictures()?).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn guide_page(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(guide::Content()).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

/// The same for everyone, so it is made once, except for the name of who looks at it.
#[stored_page]
async fn story(rsc: Rsc, Params(id): Params<u32>) -> laravel::Result<Page> {
    cache_life(CacheLife::HOURS);
    cache_tag("photos");
    let photo = data::photo(id)?;
    let nonce = laravel::str::random(24);
    laravel::view::use_csp_nonce(&nonce);
    let content = rsc.render(stories::story(photo)).await?;
    let policy = format!("object-src 'none'; base-uri 'nonce-{nonce}'");
    Ok(inertia::render("Show", props! { content => content })
        .with_header("X-Example-Policy", policy))
}

/// Nothing in it is of one visitor, so a CDN may keep it too.
#[stored_page(cdn)]
async fn about(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(stories::about()).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

/// It says `cdn`, but it has a part for the visitor, so the library must keep it from the CDN. It also makes a mistake: it
/// asks who comes first. `session: Session` does not compile here, but a whole request does, and the library gives it one
/// of nobody.
#[stored_page(cdn)]
async fn welcome(rsc: Rsc, request: laravel::http::Request) -> laravel::Result<Page> {
    let session = request.extension::<Session>();
    let name = session.and_then(|session| session.get::<String>("name"));
    let content = rsc.render(stories::welcome(name)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn write_as(session: Session, Params(name): Params<String>) -> laravel::Result<Redirect> {
    session.put("name", name);
    Ok(Redirect::to("/about"))
}

/// An app checks here who asks.
async fn preview(Params(what): Params<String>) -> laravel::Result<Redirect> {
    let mode = draft_mode().await;
    match &*what {
        "on" => mode.enable(),
        _ => mode.disable(),
    }
    Ok(Redirect::to("/about"))
}

/// For a link to a photo in a message or on another site.
async fn share_picture(Params(id): Params<u32>) -> laravel::Result<Response> {
    let photo = data::photo(id)?;
    ImageResponse::new(gallery::share_card(&photo))
        .response()
        .await
}

async fn sitemap() -> Sitemap {
    let photos = data::photos().clone();
    let photos = photos.iter().map(|photo| {
        SitemapUrl::new(format!("/photos/{}", photo.id))
            .image(format!("/images/{}.jpg", photo.file))
    });
    Sitemap::new().url("/").urls(photos)
}

async fn robots() -> RobotsTxt {
    RobotsTxt::new()
        .disallow("*", "/parts")
        .sitemap("/sitemap.xml")
}

async fn manifest() -> WebManifest<serde_json::Value> {
    WebManifest(serde_json::json!({ "name": "Photos", "start_url": "/", "display": "standalone" }))
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/", photos);
                route.get("/photos/{photo}", photo);
                route.get("/tour/{section}/{item}", tour);
                route.get("/parts/{what}", part);
                route.get("/at-once/{what}", at_once);
                route.get("/scripts", scripts);
                route.get("/outside", outside);
                route.get("/outside/more", outside_more);
                route.get("/waits/{how}", waits);
                route.get("/styled", styled);
                route.get("/pictures", pictures);
                route.get("/guide", guide_page);
                route.get("/stories/{story}", story);
                route.get("/about", about);
                route.get("/welcome", welcome);
                route.get("/as/{name}", write_as);
                route.get("/preview/{what}", preview);
            });
            routing.health("/up");
            // Files have no session.
            routing.routes(|route| {
                Images::new().qualities([75, 40]).routes(route);
                route.get("/photos/{photo}/share.png", share_picture);
                route.get("/sitemap.xml", sitemap);
                route.get("/robots.txt", robots);
                route.get("/manifest.webmanifest", manifest);
            });
        })
        .with_middleware(|middleware, _| {
            inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
        })
}

fn main() -> ExitCode {
    configure().run()
}
