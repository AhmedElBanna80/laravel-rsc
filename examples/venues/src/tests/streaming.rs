//! What the middleware sends for each kind of request.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use inertia_rsc::rust_rsc::{client_with_children, el, lazy, suspense, Node};
use inertia_rsc::Rsc;
use laravel::axum::http::StatusCode;
use laravel::http::Response;
use laravel::inertia::{self, props, Page};
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use tokio::time::sleep;

use super::{debug_app, production_app};

pub fn routes(route: &mut Router) {
    route.get("/one", one);
    route.post("/one", one);
    route.get("/two", two);
    route.get("/at-once", at_once);
    route.get("/nonce", nonce);
    route.get("/cancelled", cancelled);
    route.get("/moved", moved);
    route.get("/slow-failing", slow_failing);
    route.get("/deferred", deferred);
    route.get("/not-found", not_found);
    route.get("/by-name", by_name);
    route.get("/no-boundary", no_boundary);
    route.get("/missing", missing);
    route.get("/missing-later", missing_later);
    route.get("/two-failures", two_failures);
    route.get("/encoding", encoding);
    route.get("/counts-later", counts_later);
    route.get("/counts-and-fails", counts_and_fails);
}

/// A part that arrives `ms` milliseconds later.
fn slow(ms: u64, text: &'static str) -> Node {
    suspense(el("i", (), "wait"), async move {
        sleep(Duration::from_millis(ms)).await;
        el("p", (), text)
    })
}

async fn one(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc
        .render(el("main", (), slow(20, "</script><b>late")))
        .await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

async fn two(rsc: Rsc) -> laravel::Result<Page> {
    let a = rsc.render(el("main", (), slow(60, "first prop"))).await?;
    let plain = rsc.render(el("main", (), "nothing slow")).await?;
    let b = rsc.render(el("aside", (), slow(20, "third prop"))).await?;
    Ok(inertia::render(
        "Venues",
        props! { a => a, plain => plain, b => b },
    ))
}

/// A component that finds nothing to show.
async fn missing(rsc: Rsc) -> laravel::Result<Page> {
    let node = lazy(async {
        sleep(Duration::from_millis(5)).await;
        Err::<Node, _>(laravel::abort(404))
    });
    let content = rsc.render(el("main", (), node)).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

/// The same in a part that comes after the page, and next to it a real failure.
async fn missing_later(rsc: Rsc) -> laravel::Result<Page> {
    let missing = suspense("wait", async {
        sleep(Duration::from_millis(5)).await;
        Err::<Node, _>(laravel::abort(404))
    });
    let content = rsc.render(el("main", (), missing)).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

async fn two_failures(rsc: Rsc) -> laravel::Result<Page> {
    let missing = lazy(async { Err::<Node, _>(laravel::abort(404)) });
    let broken = suspense("wait", async {
        sleep(Duration::from_millis(5)).await;
        Err::<Node, _>(laravel::Error::from(std::io::Error::other("disk full")))
    });
    let content = rsc.render(el("main", (), [missing, broken])).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

/// What middleware that compresses would see.
async fn encoding(request: Request) -> String {
    let accepted = request.header("accept-encoding");
    format!("accepts {}", accepted.unwrap_or("nothing"))
}

async fn at_once(rsc: Rsc) -> laravel::Result<Page> {
    let node = suspense("wait", async { el("p", (), "from the cache") });
    let content = rsc.render(el("main", (), node)).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

async fn nonce(rsc: Rsc) -> laravel::Result<Page> {
    laravel::view::use_csp_nonce("n0nce");
    one(rsc).await
}

static STARTED: AtomicUsize = AtomicUsize::new(0);
static FINISHED: AtomicUsize = AtomicUsize::new(0);

async fn cancelled(rsc: Rsc) -> laravel::Result<Page> {
    let node = suspense("wait", async {
        STARTED.fetch_add(1, Ordering::SeqCst);
        sleep(Duration::from_millis(50)).await;
        FINISHED.fetch_add(1, Ordering::SeqCst);
        el("p", (), "never sent")
    });
    let content = rsc.render(el("main", (), node)).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

async fn moved(rsc: Rsc) -> laravel::Result<Response> {
    rsc.render(el("main", (), slow(20, "never sent"))).await?;
    Ok(Redirect::to("/one").into_response())
}

async fn slow_failing(rsc: Rsc) -> laravel::Result<Page> {
    let node = suspense("wait", async {
        // Laravel's helpers need the request's context.
        let url = laravel::url::to("/venues");
        sleep(Duration::from_millis(20)).await;
        lazy(async move { Err::<Node, _>(format!("no reviews at {url}")) })
    });
    let content = rsc.render(el("main", (), node)).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

async fn deferred(rsc: Rsc) -> Page {
    inertia::render(
        "Venues",
        props! {
            later => inertia::defer(async move || {
                rsc.render(el("main", (), slow(20, "deferred"))).await.expect("renders")
            }),
        },
    )
}

async fn not_found(rsc: Rsc) -> laravel::Result<Response> {
    let content = rsc.render(el("main", (), slow(20, "similar"))).await?;
    let page = inertia::render("Venues", props! { content => content });
    Ok((StatusCode::NOT_FOUND, page).into_response())
}

/// Inertia prepares these at the same time, and each request finishes them in
/// another order.
async fn by_name(rsc: Rsc) -> Page {
    static REQUESTS: AtomicUsize = AtomicUsize::new(0);
    let turn = REQUESTS.fetch_add(1, Ordering::SeqCst) as u64 % 2;
    let other = rsc.clone();
    inertia::render(
        "Venues",
        props! {
            a => inertia::lazy(async move || {
                sleep(Duration::from_millis(20 * turn)).await;
                rsc.render(el("main", (), slow(20, "first prop"))).await.expect("renders")
            }),
            b => inertia::lazy(async move || {
                sleep(Duration::from_millis(20 * (1 - turn))).await;
                other.render(el("main", (), slow(20, "second prop"))).await.expect("renders")
            }),
        },
    )
}

/// Async components that are not inside a `<Suspense>`: one in an element, one
/// in a client component, which rust-rsc puts in a boundary of its own.
async fn no_boundary(rsc: Rsc) -> laravel::Result<Page> {
    let slow = |text: &'static str| {
        lazy(async move {
            sleep(Duration::from_millis(20)).await;
            el("p", (), text)
        })
    };
    let in_client = client_with_children("FavoriteButton", (), [slow("in a client component")]);
    let node = el("main", (), (slow("waited for"), in_client));
    let content = rsc.render(node).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

/// The rows that arrive as inline scripts: `(prop number, row)`; `None` ends a prop.
fn inline_rows(html: &str) -> Vec<(u64, Option<String>)> {
    html.split("(self.__rsc=self.__rsc||[]).push(")
        .skip(1)
        .map(|rest| serde_json::from_str(rest.split(")</script>").next().unwrap()).unwrap())
        .collect()
}

fn inertia_visit(app: &Application, url: &str) -> TestRequest {
    // Inertia answers 409 unless the asset version matches.
    app.get(url)
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", version())
}

/// The version Inertia puts in every page, read once from a first visit.
pub fn version() -> &'static str {
    use std::sync::OnceLock;
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| {
        std::thread::spawn(|| {
            tokio::runtime::Runtime::new().unwrap().block_on(async {
                let response = debug_app()
                    .get("/at-once")
                    .header("X-Inertia", "true")
                    .await;
                match response.header("x-inertia-version") {
                    Some(version) => version.to_owned(),
                    None => String::new(),
                }
            })
        })
        .join()
        .unwrap()
    })
}

fn lines(response: &TestResponse) -> Vec<(String, Option<String>)> {
    response
        .text()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[laravel::test(app = debug_app)]
async fn a_first_visit_sends_the_page_then_a_script_per_row(app: Application) {
    let response = app.get("/one").await;
    response
        .assert_ok()
        .assert_header("x-accel-buffering", "no")
        .assert_header_missing("content-length");
    let html = response.text();
    let shell = html
        .find(r#"<script async type="module""#)
        .unwrap_or_else(|| panic!("no app script in {html}"));
    let first = html.find("(self.__rsc=").expect("a row");
    assert!(shell < first);
    assert!(html[..shell].contains(r#""open":1"#) || html[..shell].contains("open&quot;:1"));
    assert!(!html[..first].contains("late"));
    assert!(html[first..].contains(r"\u003c/script>"), "{html}");
    assert!(html.trim_end().ends_with("</html>"));

    let rows = inline_rows(&html);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[0].1.as_ref().unwrap().contains("</script><b>late"));
    assert_eq!(rows[1], (1, None));
}

/// So it starts when the page is there, without waiting for the slow parts.
#[laravel::test(app = debug_app)]
async fn the_app_script_comes_between_the_page_and_the_rows(app: Application) {
    let html = app.get("/one").await.text();
    let script = html.find(r#"<script async type="module""#).unwrap();
    assert!(html.find("data-page").unwrap() < script);
    assert!(script < html.find("(self.__rsc=").unwrap());
    assert_eq!(html.matches(r#" type="module""#).count(), 1);
}

#[laravel::test(app = debug_app)]
async fn each_streaming_prop_has_its_own_number(app: Application) {
    let rows = inline_rows(&app.get("/two").await.text());
    let order: Vec<_> = rows.iter().map(|(n, row)| (*n, row.is_some())).collect();
    assert_eq!(order, [(3, true), (3, false), (1, true), (1, false)]);
    assert!(rows[0].1.as_ref().unwrap().contains("third prop"));
    assert!(rows[2].1.as_ref().unwrap().contains("first prop"));
}

#[laravel::test(app = debug_app)]
async fn content_without_slow_parts_does_not_stream(app: Application) {
    let response = app.get("/at-once").await;
    response.assert_ok().assert_see("from the cache");
    let html = response.text();
    assert!(!html.contains("__rsc"), "{html}");
    assert!(!html.contains("async"), "{html}");
}

#[laravel::test(app = debug_app)]
async fn inline_scripts_carry_the_csp_nonce(app: Application) {
    let html = app.get("/nonce").await.text();
    assert_eq!(inline_rows(&html).len(), 2);
    assert_eq!(
        html.matches(r#"<script nonce="n0nce">(self.__rsc="#)
            .count(),
        2
    );
}

#[laravel::test(app = debug_app)]
async fn an_inertia_visit_gets_the_first_piece_as_json(app: Application) {
    let response = inertia_visit(&app, "/one?q=a%20b").await;
    response
        .assert_ok()
        .assert_json_path("props.content.open", 1)
        .assert_json_path("props.content.url", "/one?q=a%20b");
    let flight = response.json()["props"]["content"]["flight"].to_string();
    assert!(
        flight.contains("wait") && !flight.contains("late"),
        "{flight}"
    );
}

#[laravel::test(app = debug_app)]
async fn an_inertia_visit_cancels_the_slow_work(app: Application) {
    inertia_visit(&app, "/cancelled").await.assert_ok();
    sleep(Duration::from_millis(120)).await;
    assert_eq!(STARTED.load(Ordering::SeqCst), 1);
    assert_eq!(FINISHED.load(Ordering::SeqCst), 0);
}

#[laravel::test(app = debug_app)]
async fn a_stream_request_gets_every_row_as_named_lines(app: Application) {
    let response = inertia_visit(&app, "/two")
        .header("X-Rsc-Stream", "1")
        .await;
    response
        .assert_ok()
        .assert_header_contains("content-type", "application/x-ndjson")
        .assert_header_contains("cache-control", "no-store")
        .assert_header("x-accel-buffering", "no")
        .assert_header("x-rsc-build", env!("INERTIA_RSC_BUILD"))
        .assert_header_missing("content-length");
    let rows = lines(&response);
    let of = |n: &str| -> Vec<_> {
        rows.iter()
            .filter(|(m, _)| m == n)
            .map(|(_, r)| r.clone())
            .collect()
    };
    assert!(of("a")[0].as_ref().unwrap().contains("wait"));
    assert!(of("a")[1].as_ref().unwrap().contains("first prop"));
    assert!(of("plain")[0].as_ref().unwrap().contains("nothing slow"));
    assert!(of("b")[1].as_ref().unwrap().contains("third prop"));
    for n in ["a", "plain", "b"] {
        assert_eq!(of(n).last(), Some(&None), "prop {n} ends");
    }
}

#[laravel::test(app = debug_app)]
async fn a_stream_request_with_old_assets_is_told_to_reload(app: Application) {
    app.get("/one")
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", "old")
        .header("X-Rsc-Stream", "1")
        .await
        .assert_status(409);
}

#[laravel::test(app = debug_app)]
async fn a_partial_reload_waits_for_everything(app: Application) {
    let response = inertia_visit(&app, "/one")
        .header("X-Inertia-Partial-Component", "Venues")
        .header("X-Inertia-Partial-Data", "content")
        .await;
    response
        .assert_ok()
        .assert_see("late")
        .assert_json_missing_path("props.content.open");
}

/// The browser asks for this only when it can read the answer line by line.
#[laravel::test(app = debug_app)]
async fn a_visit_can_bring_its_slow_parts(app: Application) {
    let visit = |url: &'static str| inertia_visit(&app, url).header("X-Rsc-Visit", "1");
    let response = visit("/two").await;
    response.assert_ok().assert_header("X-Inertia", "true");
    let text = response.text();
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let content = &lines[0]["props"]["a"];
    assert_eq!(content["open"], 1);
    response.assert_header("X-Rsc-Content", content["id"].as_str().unwrap());
    let labels: Vec<_> = lines[1..]
        .iter()
        .map(|row| row[0].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["b", "b", "a", "a"], "the quickest first");

    // Without slow parts, and for a partial reload, it is an ordinary answer.
    for response in [
        visit("/no-boundary").await,
        visit("/one")
            .header("X-Inertia-Partial-Component", "Venues")
            .header("X-Inertia-Partial-Data", "content")
            .await,
    ] {
        response.assert_ok().assert_header_missing("X-Rsc-Content");
        assert_eq!(response.json()["component"], "Venues");
    }
}

/// It may not run scripts, and it is in no hurry.
#[laravel::test(app = debug_app)]
async fn a_crawler_waits_for_everything(app: Application) {
    let response = app
        .get("/one")
        .header("User-Agent", "Mozilla/5.0 (compatible; bingbot/2.0)")
        .await;
    let html = response.text();
    assert!(html.contains("late") && !html.contains("__rsc"), "{html}");
}

/// As for a visitor: one broken part must not take a page out of a search index.
#[laravel::test(app = production_app)]
async fn a_crawler_gets_the_page_around_a_part_that_fails(app: Application) {
    let response = app
        .get("/slow-failing")
        .header("User-Agent", "Mozilla/5.0 (compatible; bingbot/2.0)")
        .await;
    response.assert_ok().assert_dont_see("no reviews");
    assert!(response.text().contains(":E{"), "{}", response.text());
    response.assert_reported::<inertia_rsc::RenderFailed>();
}

/// As with `notFound()` in Next.js.
#[laravel::test(app = production_app)]
async fn an_error_of_laravel_keeps_its_status(app: Application) {
    app.get("/missing").await.assert_not_found();
}

#[laravel::test(app = production_app)]
async fn an_expected_outcome_is_not_logged_as_a_failure(app: Application) {
    let response = app.get("/missing-later").await;
    response.assert_ok();
    assert!(response.text().contains(":E{"), "{}", response.text());
    response.assert_nothing_reported();
}

/// A 404 must not hide what is really broken.
#[laravel::test(app = production_app)]
async fn the_worst_failure_decides(app: Application) {
    let response = app.get("/two-failures").await;
    response.assert_server_error();
    response.assert_reported::<std::io::Error>();
}

/// Nothing can be added to a page that was compressed.
#[laravel::test(app = debug_app)]
async fn a_page_that_may_get_slow_parts_is_not_compressed(app: Application) {
    let get = || app.get("/encoding").header("Accept-Encoding", "gzip");
    get().await.assert_see("accepts nothing");
    let visit = || inertia_visit(&app, "/encoding").header("Accept-Encoding", "gzip");
    visit()
        .header("X-Rsc-Visit", "1")
        .await
        .assert_see("accepts nothing");
    visit()
        .header("X-Inertia-Partial-Component", "Venues")
        .await
        .assert_see("accepts gzip");
}

#[laravel::test(app = debug_app)]
async fn a_deferred_prop_waits_for_everything(app: Application) {
    inertia_visit(&app, "/deferred")
        .header("X-Inertia-Partial-Component", "Venues")
        .header("X-Inertia-Partial-Data", "later")
        .await
        .assert_ok()
        .assert_see("deferred")
        .assert_json_missing_path("props.later.open");
}

#[laravel::test(app = debug_app)]
async fn a_post_waits_for_everything(app: Application) {
    app.post("/one")
        .header("X-Inertia", "true")
        .header("Sec-Fetch-Site", "same-origin")
        .await
        .assert_ok()
        .assert_see("late")
        .assert_json_missing_path("props.content.open");
}

#[laravel::test(app = debug_app)]
async fn a_redirect_passes_through(app: Application) {
    let response = app.get("/moved").await;
    response.assert_redirect_to("/one");
    assert!(!response.text().contains("__rsc"));
}

#[laravel::test(app = production_app)]
async fn a_failing_slow_part_is_reported_and_hidden_from_the_browser(app: Application) {
    let response = app.get("/slow-failing").await;
    response.assert_ok().assert_dont_see("no reviews");
    let rows = inline_rows(&response.text());
    assert!(
        rows.iter()
            .any(|(_, row)| row.as_ref().is_some_and(|r| r.contains(":E{"))),
        "{rows:?}"
    );
    assert_eq!(rows.last(), Some(&(1, None)));
    response.assert_reported::<inertia_rsc::RenderFailed>();

    // Two failures of the same part can be told apart in the log.
    let id =
        |rows: &[(u64, Option<String>)]| id_shown(rows.iter().filter_map(|(_, r)| r.as_deref()));
    let again = inline_rows(&app.get("/slow-failing").await.text());
    assert_ne!(id(&rows), id(&again));
}

/// What the browser gets as `error.digest`.
fn id_shown<'a>(mut rows: impl Iterator<Item = &'a str>) -> String {
    rows.find_map(|row| row.split_once(":E{\"digest\":\"")?.1.split_once('"'))
        .expect("a failed part")
        .0
        .to_owned()
}

/// Inertia keeps the old prop when the new one is equal, and then nothing would
/// ask for the slow parts, which may have changed.
#[laravel::test(app = debug_app)]
async fn open_content_differs_in_each_response(app: Application) {
    let id = |response: &TestResponse| response.json()["props"]["content"]["id"].to_string();
    let first = inertia_visit(&app, "/one").await;
    let second = inertia_visit(&app, "/one").await;
    assert!(id(&first).len() > 10);
    assert_ne!(id(&first), id(&second));
}

#[laravel::test(app = debug_app)]
async fn a_page_with_another_status_streams_too(app: Application) {
    let first = app.get("/not-found").await;
    first.assert_not_found();
    assert_eq!(inline_rows(&first.text()).len(), 2);
    let stream = inertia_visit(&app, "/not-found")
        .header("X-Rsc-Stream", "1")
        .await;
    stream.assert_not_found();
    assert_eq!(lines(&stream).len(), 3);
}

#[laravel::test(app = debug_app)]
async fn slow_parts_are_matched_by_prop_name(app: Application) {
    for _ in 0..2 {
        let response = inertia_visit(&app, "/by-name")
            .header("X-Rsc-Stream", "1")
            .await;
        for (name, row) in lines(&response) {
            let other = if name == "a" {
                "second prop"
            } else {
                "first prop"
            };
            assert!(!row.unwrap_or_default().contains(other), "{name}");
        }
    }
}

#[laravel::test(app = debug_app)]
async fn an_async_component_without_suspense_is_waited_for(app: Application) {
    inertia_visit(&app, "/no-boundary")
        .await
        .assert_ok()
        .assert_see("waited for")
        .assert_see("in a client component")
        .assert_json_missing_path("props.content.open");
}

static COUNTED: AtomicUsize = AtomicUsize::new(0);

/// Work for after the response, from the handler and from a slow part.
async fn counts_later(rsc: Rsc) -> laravel::Result<Page> {
    let count = || async {
        COUNTED.fetch_add(1, Ordering::SeqCst);
    };
    inertia_rsc::after(count()).await;
    let node = suspense("wait", async move {
        sleep(Duration::from_millis(30)).await;
        inertia_rsc::after(count()).await;
        el("p", (), COUNTED.load(Ordering::SeqCst).to_string())
    });
    let content = rsc.render(el("main", (), node)).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

async fn counts_and_fails() -> laravel::Result<Page> {
    inertia_rsc::after(async {
        COUNTED.fetch_add(100, Ordering::SeqCst);
        Err::<(), _>(laravel::abort(500)) // Only logged.
    })
    .await;
    Err(laravel::abort(404))
}

#[laravel::test(app = production_app)]
async fn work_for_later_waits_for_the_whole_response(app: Application) {
    let response = app.get("/counts-later").await;
    // The slow part saw that nothing had been counted before it was sent.
    response.assert_see("\\\"children\\\":\\\"0\\\"");
    sleep(Duration::from_millis(20)).await;
    assert_eq!(COUNTED.load(Ordering::SeqCst), 2);
    app.get("/counts-and-fails").await.assert_status(404);
    sleep(Duration::from_millis(20)).await;
    assert_eq!(COUNTED.load(Ordering::SeqCst), 102);
}

/// A page that is fetched in advance: what is ready, and no slow work.
#[laravel::test(app = production_app)]
async fn a_shell_ends_at_once_and_stops_the_slow_work(app: Application) {
    let shell = |url: &str| inertia_visit(&app, url).header("X-Rsc-Shell", "1");
    let page = shell("/one").await;
    page.assert_ok()
        .assert_see("\"shell\":true")
        .assert_see("wait");
    page.assert_dont_see("late");
    shell("/at-once").await.assert_dont_see("\"shell\"");
}

/// Laravel gives its own title precedence over one from Node, so ours becomes part of it.
#[laravel::test(app = production_app)]
async fn the_title_from_rust_is_in_the_first_html(app: Application) {
    app.get("/links").await.assert_see_in_order(&[
        "<title data-inertia=\"title\">Links &amp; &lt;/title&gt;&lt;b&gt;more</title>",
        "content=\"Every kind of &quot;link&quot;\"",
        "</head>",
    ]);
}
