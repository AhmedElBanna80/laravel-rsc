//! The wedding venues example: an Inertia page whose content is a server
//! component written in `resources/rsx/pages.rsx`.
mod actions;
mod data;
#[cfg(test)]
mod handwritten;
mod measure;
#[cfg(test)]
mod tests;
inertia_rsc::rsx_mod!(pages);
inertia_rsc::rsx_mod!(venues::compare);
inertia_rsc::rsx_mod!(links);
inertia_rsc::rsx_mod!(table);
inertia_rsc::rsx_mod!(guest_book);
inertia_rsc::rsx_mod!(failures);
inertia_rsc::rsx_mod!(forecast);

use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use inertia_rsc::Rsc;
use laravel::axum::extract::Query;
use laravel::foundation::ApplicationBuilder;
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;

struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {}

#[derive(serde::Deserialize)]
struct Search {
    #[serde(default)]
    q: String,
}

async fn venues(rsc: Rsc, Query(search): Query<Search>) -> laravel::Result<Page> {
    let content = rsc.render(pages::venues_page(&search.q)).await?;
    Ok(inertia::render(
        "Venues",
        props! { query => search.q, content => content },
    ))
}

/// Two streaming props, on a page whose Content-Security-Policy allows no
/// inline script without this request's nonce.
async fn compare_venues(rsc: Rsc) -> laravel::Result<Page> {
    static VERSION: AtomicU64 = AtomicU64::new(1);
    let version = VERSION.fetch_add(1, Ordering::Relaxed);
    let nonce = laravel::str::random(24);
    laravel::view::use_csp_nonce(&nonce);

    let venue = |id| compare::venue(data::find(id).expect("a venue in the data"), version);
    let left = rsc.render(venue(1)).await?;
    let right = rsc.render(venue(2)).await?;
    // React's development build needs `eval`.
    let development = !laravel::view::vite_react_refresh().as_str().is_empty();
    let eval = if development { " 'unsafe-eval'" } else { "" };
    let policy = format!("script-src 'nonce-{nonce}' 'strict-dynamic'{eval}; object-src 'none'");
    Ok(
        inertia::render("Compare", props! { left => left, right => right })
            .with_header("Content-Security-Policy", policy),
    )
}

async fn links_page(rsc: Rsc) -> laravel::Result<Page> {
    let home = laravel::url::to("/");
    let content = rsc.render(links::links(&home)).await?;
    Ok(inertia::render("Links", props! { content => content }))
}

async fn guest_book_page(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(guest_book::guest_book()).await?;
    Ok(inertia::render("GuestBook", props! { content => content }))
}

#[derive(serde::Deserialize)]
struct Failing {
    /// Milliseconds since 1970. Without it the reviews always fail.
    until: Option<u64>,
}

async fn failures_page(rsc: Rsc, Query(failing): Query<Failing>) -> laravel::Result<Page> {
    let until = failing
        .until
        .map_or(SystemTime::now() + Duration::from_secs(3600), |until| {
            SystemTime::UNIX_EPOCH + Duration::from_millis(until)
        });
    let contained = rsc.render(failures::contained(until)).await?;
    let fallback = rsc.render(failures::uncontained(until)).await?;
    let bare = rsc.render(failures::uncontained(until)).await?;
    let fragile = rsc.render(failures::fragile()).await?;
    Ok(inertia::render(
        "Failures",
        props! { contained => contained, fallback => fallback, bare => bare, fragile => fragile },
    ))
}

#[derive(serde::Deserialize)]
struct City {
    city: String,
}

#[derive(serde::Deserialize)]
struct Steps {
    at: Option<u32>,
}

/// In the browser the second step fails, the third is slow and a part of the fourth fails, inside a layout with a form.
async fn steps_page(Query(Steps { at }): Query<Steps>) -> Page {
    inertia::render("Steps", props! { at => at.unwrap_or(1) })
}

async fn forecast_page(rsc: Rsc, Query(City { city }): Query<City>) -> laravel::Result<Page> {
    let content = rsc.render(forecast::page(city)).await?;
    Ok(inertia::render("Forecasts", props! { content => content }))
}

async fn deferred_content(rsc: Rsc) -> Page {
    let forever = SystemTime::now() + Duration::from_secs(3600);
    let venue = rsc.clone();
    inertia::render(
        "DeferredContent",
        props! {
            venue => inertia::defer(async move || {
                venue.render(compare::venue(data::find(1).expect("a venue in the data"), 1)).await
            }),
            broken => inertia::defer(async move || {
                rsc.render(failures::uncontained(forever)).await
            }).rescue(),
        },
    )
}

fn web(route: &mut Router) {
    route.get("/", venues);
    route.get("/compare", compare_venues);
    route.get("/links", links_page);
    route.get("/measure", measure::start);
    route.get("/measure/rsc", measure::rsc);
    route.get("/measure/inertia", measure::inertia);
    route.get("/guest-book", guest_book_page);
    route.get("/failures", failures_page);
    route.get("/steps", steps_page);
    route.get("/forecast", forecast_page);
    route.get("/deferred-content", deferred_content);
    #[cfg(test)]
    tests::routes(route);
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(web);
        })
        .with_middleware(|middleware, _| {
            #[cfg(test)]
            middleware.web(|web| {
                web.append(tests::ReadOnly);
            });
            inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
        })
}

fn main() -> ExitCode {
    configure().run()
}
