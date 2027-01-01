//! `#[stored_page]`: Next.js's static pages, with `connection()`, `revalidatePath` and draft mode.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use inertia_rsc::rust_rsc::{el, lazy, suspense};
use inertia_rsc::{
    action, cache_life, cache_tag, cached, connection, draft_mode, export_pages,
    export_pages_under, on_request_error, revalidate_path, store_pages, stored_page, update_tag,
    use_cache, CacheLife, Consent, ErrorKind, FindCalls, Rsc, RscMiddleware, StoredPages,
};
use laravel::inertia::{self, props, Page};
use laravel::session::Session;
use laravel::testing::prelude::*;
use laravel::testing::TestResponse;
use laravel::Result;

struct Shared;

impl inertia::Middleware for Shared {
    fn root_view(&self, page: &inertia::RootPage<'_>) -> Result<laravel::view::Html> {
        Ok(page.body())
    }
}

fn app() -> Application {
    app_with("true")
}

fn in_production() -> Application {
    app_with("false")
}

fn app_with(debug: &str) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", debug),
            ("CACHE_STORE", "memory"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
        ])
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/plain", plain);
                route.get("/photos/{photo}", photo);
                route.get("/visitor", visitor);
                route.get("/gone", gone);
                route.get("/agreed", agreed);
                route.get("/fails/{key}", fails);
                route.get("/outside", outside);
                route.get("/short", short);
                route.get("/slow-outside/{what}", slow_outside);
                route.get("/names/{name}", name);
                route.get("/docs/new", plain);
                route.get("/docs/{doc}", name);
                route.get("/draft/{what}", draft);
                route.get("/ordinary", ordinary);
                route.get("/cdn/{what}", for_a_cdn);
                route.get("/static/{what}", must_be_static);
            });
        })
        .with_middleware(|middleware, _| {
            middleware.append(FindCalls);
            middleware.append(Language);
            middleware.trust_proxies(["*"]);
            middleware.web(|web| {
                web.prepend(StoredPages);
                web.append(RscMiddleware::new("test", ""));
                web.append(inertia_rsc::inertia_middleware(Shared));
            });
        })
        .create()
}

fn with_photos_only() -> Application {
    with_photos_only_and(|_| {})
}

fn with_photos_only_and(more: fn(&mut Router)) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            ("APP_URL", "https://shop.test"),
            ("APP_DEBUG", "false"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
        ])
        .with_routing(move |routing, _| {
            routing.web(move |route: &mut Router| {
                route.get("/photos/{photo}", photo);
                route.get("/titles/{title}", title);
                route.get("/ordinary", ordinary);
                more(route);
            });
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["*"]);
            middleware.web(|web| {
                web.prepend(StoredPages);
                web.append(RscMiddleware::new("test", ""));
                web.append(inertia_rsc::inertia_middleware(Shared));
            });
        })
        .create()
}

macro_rules! counter {
    ($($name:ident)*) => { $(static $name: AtomicU32 = AtomicU32::new(0);)* };
}
counter!(PLAIN PHOTO VISITOR GONE FAILS SHORT);
fn next(counter: &AtomicU32) -> u32 {
    counter.fetch_add(1, Ordering::SeqCst) + 1
}
fn show(content: inertia_rsc::ServerContent) -> Page {
    inertia::render("Show", props! { content => content })
}

#[stored_page]
async fn plain(rsc: Rsc) -> Result<Page> {
    let made = next(&PLAIN);
    let slow = suspense("waiting", async move {
        tokio::time::sleep(Duration::from_millis(20)).await;
        el("p", (), format!("slow {made}"))
    });
    Ok(show(rsc.render(el("main", (), slow)).await?))
}

async fn photo_paths() -> Result<Vec<String>> {
    Ok(vec!["/photos/1".into(), "/photos/2".into()])
}

async fn title_paths() -> Result<Vec<String>> {
    Ok(vec!["/titles/één twee".to_owned()])
}

#[stored_page(paths = title_paths)]
async fn title(rsc: Rsc, Params(title): Params<String>) -> Result<Page> {
    Ok(show(rsc.render(title).await?))
}

#[stored_page(paths = photo_paths)]
async fn photo(rsc: Rsc, Params(id): Params<u32>) -> Result<Page> {
    cache_life(CacheLife::HOURS);
    cache_tag(format!("photo:{id}"));
    let made = next(&PHOTO);
    let title = cached(
        &format!("title:{id}"),
        ["titles"],
        CacheLife::DAYS,
        async || Ok("Dunes".to_owned()),
    )
    .await?;
    Ok(show(
        rsc.render(el("h1", (), format!("{title} {id} made {made}")))
            .await?,
    ))
}

#[stored_page]
async fn visitor(rsc: Rsc, request: laravel::http::Request) -> Result<Page> {
    let made = next(&VISITOR);
    let seen = request
        .headers()
        .keys()
        .map(|name| name.as_str().to_owned())
        .collect::<Vec<_>>()
        .join(" ");
    let one = suspense("who?", async move {
        let session = connection().await.extract::<Session>().await.unwrap();
        let name = session.get::<String>("name");
        el(
            "p",
            (),
            format!("hello {}", name.unwrap_or_else(|| "guest".into())),
        )
    });
    let all = suspense("wait", async move {
        tokio::time::sleep(Duration::from_millis(10)).await;
        el("p", (), format!("for all, made {made}"))
    });
    Ok(show(
        rsc.render(el("main", (), (el("i", (), seen), one, all)))
            .await?,
    ))
}

#[stored_page]
async fn gone(rsc: Rsc) -> Result<Page> {
    if next(&GONE) == 1 {
        return Err(laravel::abort(404));
    }
    Ok(show(rsc.render("here").await?))
}

#[stored_page]
async fn fails(rsc: Rsc, Params(_key): Params<String>) -> Result<Page> {
    let part = suspense("wait", async {
        tokio::task::yield_now().await;
        if next(&FAILS) == 1 {
            panic!("no database");
        }
        el("p", (), "it works")
    });
    Ok(show(rsc.render(part).await?))
}

#[stored_page]
async fn outside(rsc: Rsc) -> Result<Page> {
    connection().await;
    Ok(show(rsc.render("never").await?))
}

/// Before the stored pages, as for an app whose language depends on a header.
#[derive(Debug, Clone)]
struct Language;

impl laravel::http::Middleware for Language {
    async fn handle(
        &self,
        request: laravel::http::Request,
        next: laravel::http::Next,
    ) -> Result<laravel::http::Response> {
        if let Some(language) = request.headers().get("x-language") {
            laravel::lang::set_locale(language.to_str()?);
        }
        Ok(next.run(request).await)
    }
}

/// A slow component without `<Suspense>` next to one that is for the visitor.
#[stored_page]
async fn slow_outside(rsc: Rsc, Params(what): Params<String>) -> Result<Page> {
    let slow = lazy(async move {
        tokio::time::sleep(Duration::from_millis(5)).await;
        match &*what {
            "fails" => panic!("no photos"),
            "waits" => drop(connection().await),
            _ => {}
        }
        // One in what it gives, with a part of its own that waits.
        lazy(async {
            let more = suspense("who else?", async { visitor_only().await });
            el("div", (), ("photos", more))
        })
    });
    let page = el(
        "main",
        (),
        (slow, suspense("who?", async { visitor_only().await })),
    );
    Ok(show(rsc.render(page).await?))
}
async fn visitor_only() -> &'static str {
    connection().await;
    "for you"
}

#[stored_page]
async fn name(rsc: Rsc, request: laravel::http::Request) -> Result<Page> {
    counter!(NAME);
    let (made, ip, site) = (next(&NAME), request.ip(), request.origin().to_owned());
    let language = laravel::lang::locale();
    Ok(show(
        rsc.render(format!("made {made} for {ip} at {site} in {language}"))
            .await?,
    ))
}

#[stored_page]
async fn short(rsc: Rsc) -> Result<Page> {
    cache_life(CacheLife::new(Duration::ZERO, Duration::from_secs(60)));
    let made = next(&SHORT);
    Ok(show(rsc.render(format!("made {made}")).await?))
}

#[allow(non_snake_case)]
async fn Greeting() -> inertia_rsc::Node {
    connection().await;
    "hello, you".into()
}

/// It says that nothing in it depends on the visitor.
#[stored_page(static)]
async fn must_be_static(rsc: Rsc, Params(what): Params<String>) -> Result<Page> {
    let part = match &*what {
        "visitor" => suspense("who?", Greeting()),
        _ => suspense("...", async { "the same for all" }),
    };
    Ok(show(rsc.render(el("main", (), part)).await?))
}

#[stored_page(static)]
async fn always_static(rsc: Rsc) -> Result<Page> {
    let part = suspense("who?", Greeting());
    Ok(show(rsc.render(el("main", (), part)).await?))
}

/// A CDN may keep this one, if it is the same for everyone.
#[stored_page(cdn)]
async fn for_a_cdn(
    rsc: Rsc,
    Params(what): Params<String>,
    request: laravel::http::Request,
) -> Result<Page> {
    cache_life(CacheLife::MINUTES);
    let address = request
        .uri()
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();
    match &*what {
        "gap" => {
            let part = suspense("who?", async { visitor_only().await });
            Ok(show(rsc.render(part).await?))
        }
        "nonce" => {
            laravel::view::use_csp_nonce("nonce-of-this-response");
            let text = "nonce-of-this-response, and from someone: rsc-stored-nonce";
            let content = rsc.render(text).await?;
            Ok(show(content))
        }
        "gone" => Err(laravel::abort(404)),
        "link" => Ok(show(rsc.render(laravel::url::to("/login")).await?)),
        "accept" => Ok(show(
            rsc.render(format!(
                "json {} ajax {}",
                request.wants_json(),
                request.headers().contains_key("x-requested-with")
            ))
            .await?,
        )),
        "once" => {
            cache_life(CacheLife::new(Duration::ZERO, Duration::from_secs(60)));
            Ok(show(rsc.render("old at once").await?))
        }
        _ => Ok(show(rsc.render(format!("for all{address}")).await?)),
    }
}

async fn draft(Params(what): Params<String>) -> Result<String> {
    let mode = draft_mode().await;
    match &*what {
        "on" => mode.enable(),
        "off" => mode.disable(),
        _ => {}
    }
    Ok(format!("{}", mode.is_enabled()))
}

/// Not stored: `connection` does nothing here, also outside `<Suspense>`.
async fn ordinary(rsc: Rsc) -> Result<Page> {
    connection().await;
    Ok(show(rsc.render("ordinary").await?))
}

/// What the browser has, as text.
fn flight(response: &TestResponse) -> String {
    response.assert_ok();
    let page = response.text();
    let first: serde_json::Value = serde_json::from_str(page.lines().next().unwrap()).unwrap();
    first["props"]["content"]["flight"]
        .as_str()
        .unwrap()
        .to_owned()
}

macro_rules! visit {
    ($app:expr, $url:expr $(, $name:expr => $value:expr)*) => {
        $app.get($url).header("X-Inertia", "true").header("X-Inertia-Version", "")$(.header($name, $value))*.await
    };
}

#[laravel::test(app = app)]
async fn it_is_made_once_with_its_slow_parts(app: Application) {
    let first = visit!(app, "/plain", "X-Rsc-Visit" => "1");
    first.assert_header("x-rsc-stored", "made");
    let second = visit!(app, "/plain", "X-Rsc-Visit" => "1");
    second.assert_header("x-rsc-stored", "hit");
    assert_eq!(first.text(), second.text());
    assert!(flight(&second).contains("slow"), "{}", second.text());
    assert!(second.json()["props"]["content"]["open"].is_null());
    second
        .assert_header("x-inertia", "true")
        .assert_header_missing("set-cookie");
}

/// The visitor's cookies, headers and session, and what they ask for with those.
#[stored_page]
async fn agreed(rsc: Rsc, request: laravel::http::Request) -> Result<Page> {
    // As an argument it does not compile.
    let consent = request.extension::<Consent>().cloned().unwrap_or_default();
    let own = suspense("who?", async {
        let consent: Consent = connection().await.extract().await.unwrap();
        format!("yours: {:?}", consent.answer("analytics"))
    });
    let page = el(
        "p",
        (),
        (format!("all: {:?} ", consent.answer("analytics")), own),
    );
    Ok(show(rsc.render(page).await?))
}

#[laravel::test(app = app)]
async fn what_one_visitor_has_agreed_to_is_not_stored(app: Application) {
    for answer in ["1", "0"] {
        let page = app
            .get("/agreed")
            .header("Cookie", format!("rsc_consent=analytics={answer}"))
            .await;
        page.assert_ok()
            .assert_see("all: None")
            .assert_dont_see("yours: Some");
    }
}

#[laravel::test(app = app)]
async fn nothing_of_a_visitor_is_in_it(app: Application) {
    let ann = || {
        app.get("/visitor")
            .with_session(serde_json::json!({ "name": "Ann" }))
            .header("X-Inertia", "true")
            .header("X-Inertia-Version", "")
            .header("Authorization", "Bearer secret")
            .header("User-Agent", "Ann's browser")
            .header("X-Api-Key", "k")
    };
    let stored = ann().await;
    let shell = flight(&stored);
    let seen = shell
        .split("\"i\",null,")
        .nth(1)
        .unwrap()
        .split('}')
        .next()
        .unwrap()
        .to_owned();
    for name in ["cookie", "authorization", "user-agent", "x-api-key"] {
        assert!(!seen.contains(name), "{seen}");
    }
    assert!(
        !stored.text().contains("Ann") && !stored.text().contains("hello"),
        "{}",
        stored.text()
    );
    // The slow part that is for everyone is in it. The other one is left open.
    assert!(shell.contains("for all"), "{shell}");
    let content = &stored.json()["props"]["content"];
    assert_eq!(
        (&content["shell"], &content["stored"]),
        (&true.into(), &true.into())
    );
    assert!(content["open"].is_u64());
    stored.assert_header_missing("set-cookie");

    let own = ann()
        .header("X-Rsc-Own", "1")
        .header("X-Rsc-Visit", "1")
        .await;
    own.assert_header_missing("x-rsc-stored");
    assert!(own.text().contains("hello Ann"), "{}", own.text());
    assert!(!own.text().contains("\"shell\""));
    assert!(ann().await.text() == stored.text());
}

#[laravel::test(app = app)]
async fn tags_and_addresses_expire_it(app: Application) {
    let made = async |id: u32| flight(&visit!(app, &format!("/photos/{id}")));
    let (one, two) = (made(1).await, made(2).await);
    assert_eq!((made(1).await, made(2).await), (one.clone(), two.clone()));
    let expire = async |tag: &'static str| app.scope(async || update_tag(tag).await).await.unwrap();
    // A tag of the page itself, and one of a cached function in it.
    expire("photo:1").await;
    let newer = made(1).await;
    assert_ne!(newer, one);
    assert_eq!(made(2).await, two);
    expire("titles").await;
    let (one, two) = (made(1).await, made(2).await);
    assert_ne!(newer, one);

    let path = async |path: &'static str| {
        app.scope(async || revalidate_path(path).await)
            .await
            .unwrap()
    };
    path("/photos/1").await;
    assert_ne!(made(1).await, one);
    assert_eq!(made(2).await, two);
    path("/photos/{photo}").await;
    assert_ne!(made(2).await, two);
}

#[laravel::test(app = app)]
async fn only_a_page_that_works_is_kept(app: Application) {
    visit!(app, "/gone").assert_not_found();
    assert!(flight(&visit!(app, "/gone")).contains("here"));

    static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());
    on_request_error(|error, at| {
        let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
        told.push(format!(
            "{} {:?} {} {}",
            at.url,
            at.route,
            at.kind,
            at.digest.is_some()
        ));
        let error = error.to_string();
        // The component and its line, as in every other error.
        let has_place = error.contains("no photos, in ") && error.contains("stored_page.rs:");
        assert!(at.url != "/slow-outside/fails" || has_place, "{error}");
        assert!(!error.is_empty());
    });
    visit!(app, "/slow-outside/fails").assert_server_error();
    let first = visit!(app, "/fails/x");
    // The visitor's own page shows what is wrong.
    assert_eq!(first.json()["props"]["content"]["shell"], true);
    let told = TOLD
        .lock()
        .unwrap()
        .iter()
        .filter(|text| text.starts_with("/fails"))
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        told,
        [format!(
            "/fails/x Some(\"/fails/{{key}}\") {} true",
            ErrorKind::StoredPage
        )]
    );
    assert!(flight(&visit!(app, "/fails/x")).contains("it works"));
}

#[laravel::test(app = app)]
async fn what_is_slow_outside_suspense_is_in_it(app: Application) {
    let page = visit!(app, "/slow-outside/x");
    let shell = flight(&page);
    assert!(
        shell.contains("photos") && !shell.contains("for you"),
        "{shell}"
    );
    assert!(
        shell.contains("who?") && shell.contains("who else?"),
        "{shell}"
    );
    assert_eq!(page.json()["props"]["content"]["shell"], true);
    visit!(app, "/slow-outside/x").assert_header("x-rsc-stored", "hit");
    visit!(app, "/slow-outside/fails").assert_server_error();
    // It has nothing to show until the visitor is known.
    visit!(app, "/slow-outside/waits").assert_server_error();
}

#[laravel::test(app = app)]
async fn it_does_not_know_where_the_visitor_is(app: Application) {
    let page = flight(&visit!(app, "/names/ann", "X-Forwarded-For" => "203.0.113.5"));
    assert!(page.contains("for 0.0.0.0 at"), "{page}");
}

#[laravel::test(app = app)]
async fn each_language_has_its_own(app: Application) {
    let nl = flight(&visit!(app, "/names/ann", "X-Language" => "nl"));
    assert!(nl.contains("in nl"), "{nl}");
    let fr = flight(&visit!(app, "/names/ann", "X-Language" => "fr"));
    assert!(fr.contains("in fr"), "{fr}");
}

#[laravel::test(app = app)]
async fn an_address_can_be_expired_as_people_write_it(app: Application) {
    let made = async || flight(&visit!(app, "/names/%C3%A9"));
    let first = made().await;
    assert_eq!(made().await, first);
    app.scope(async || revalidate_path("/names/é").await)
        .await
        .unwrap();
    assert_ne!(made().await, first);
}

#[laravel::test(app = app)]
async fn an_old_one_is_shown_while_it_is_made_again(app: Application) {
    let first = flight(&visit!(app, "/short"));
    assert_eq!(flight(&visit!(app, "/short")), first);
    for _ in 0..200 {
        if SHORT.load(Ordering::SeqCst) >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_ne!(flight(&visit!(app, "/short")), first);
}

#[laravel::test(app = app)]
async fn some_requests_get_a_page_of_their_own(app: Application) {
    visit!(app, "/plain?page=2").assert_header_missing("x-rsc-stored");
    visit!(app, "/plain", "X-Rsc-Slot" => "modal").assert_header_missing("x-rsc-stored");
    visit!(app, "/plain", "User-Agent" => "Googlebot/2.1").assert_header_missing("x-rsc-stored");
    visit!(app, "/ordinary")
        .assert_header_missing("x-rsc-stored")
        .assert_ok();
}

#[laravel::test(app = app)]
async fn connection_needs_a_fallback(app: Application) {
    static SAID: AtomicBool = AtomicBool::new(false);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        if panic
            .to_string()
            .contains("outside `<Suspense>` in a stored page")
        {
            SAID.store(true, Ordering::SeqCst);
        }
        before(panic);
    }));
    visit!(app, "/outside").assert_server_error();
    assert!(SAID.load(Ordering::SeqCst));
}

#[laravel::test(app = app)]
async fn an_editor_in_draft_mode_sees_nothing_stored(app: Application) {
    #[use_cache]
    async fn number() -> Result<u32> {
        counter!(NUMBER);
        Ok(next(&NUMBER))
    }
    app.get("/draft/none")
        .await
        .assert_see("false")
        .assert_header_missing("x-rsc-stored");
    let on = app.get("/draft/on").await;
    on.assert_cookie_present("rsc_draft");
    app.get("/draft/none")
        .with_cookies_from(&on)
        .await
        .assert_see("true");
    app.get("/draft/none")
        .header("Cookie", "rsc_draft=inertia-rsc:draft")
        .await
        .assert_see("false");
    let page = app
        .get("/plain")
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", "");
    page.with_cookies_from(&on)
        .await
        .assert_header_missing("x-rsc-stored");
    app.travel(25.hours());
    app.get("/draft/none")
        .with_cookies_from(&on)
        .await
        .assert_see("false");
    app.travel_back();
    let off = app.get("/draft/off").with_cookies_from(&on).await;
    off.assert_cookie_expired("rsc_draft");

    app.scope(async || {
        assert_eq!((number().await.unwrap(), number().await.unwrap()), (1, 1));
        draft_mode().await.enable();
        assert_eq!((number().await.unwrap(), number().await.unwrap()), (2, 3));
        draft_mode().await.disable();
        assert_eq!(number().await.unwrap(), 1);
    })
    .await;
}

#[laravel::test(app = app)]
async fn pages_can_be_made_in_advance(app: Application) {
    // One of the others does not work without a visitor.
    let error = store_pages(&app).await.unwrap_err().to_string();
    assert!(
        error.contains("/outside was not stored") || error.contains("/gone was not stored"),
        "{error}"
    );

    let app = with_photos_only();
    let paths = store_pages(&app).await.unwrap();
    assert_eq!(paths, ["/photos/1", "/photos/2", "/titles/één twee"]);
    let page = visit!(app, "/titles/%C3%A9%C3%A9n%20twee", "Host" => "shop.test", "X-Forwarded-Proto" => "https");
    page.assert_header("x-rsc-stored", "hit");
    // As a proxy that ends TLS asks for it.
    let page = visit!(app, "/photos/1", "Host" => "shop.test", "X-Forwarded-Proto" => "https");
    page.assert_header("x-rsc-stored", "hit");
}

const NOT_SHARED: &str = "private, no-cache, no-store, max-age=0, must-revalidate";

fn cache_control(response: &TestResponse) -> String {
    let value = response.headers().get("cache-control");
    value.map_or_else(String::new, |value| value.to_str().unwrap().to_owned())
}

#[laravel::test(app = app)]
async fn a_cdn_may_keep_a_page_that_is_the_same_for_everyone(app: Application) {
    let page = app.get("/cdn/x").await;
    page.assert_ok();
    let control = cache_control(&page);
    assert_eq!(
        control,
        "public, max-age=0, s-maxage=60, stale-while-revalidate=3540"
    );
    let vary = page.headers().get_all("vary").iter();
    let vary = vary
        .map(|value| value.to_str().unwrap())
        .collect::<Vec<_>>()
        .join(", ");
    assert!(vary.contains("X-Inertia, X-Inertia-Version"), "{vary}");
    // Other stored pages are as they were.
    assert!(!cache_control(&app.get("/plain").await).contains("s-maxage"));
}

/// A CDN that ignores `Vary` has one answer for each address.
#[laravel::test(app = app)]
async fn a_visit_is_kept_at_an_address_of_its_own(app: Application) {
    let ask = |url: &str, version: &str| {
        app.get(url)
            .header("X-Inertia", "true")
            .header("X-Inertia-Version", version)
    };
    let at_the_page = ask("/cdn/x", "").await;
    at_the_page.assert_header("x-inertia", "true");
    assert_eq!(cache_control(&at_the_page), NOT_SHARED);
    let own = ask("/cdn/x?_rsc=", "").await;
    assert!(cache_control(&own).contains("s-maxage"));
    own.assert_header_missing("set-cookie");
    // The app does not see it, so it is the same page.
    assert_eq!(own.text(), at_the_page.text());
    assert_eq!(own.json()["url"], "/cdn/x");
    // Someone puts the document, or another version, where visits get theirs.
    let document = app.get("/cdn/x?_rsc=").await;
    assert_eq!(cache_control(&document), NOT_SHARED);
    let other = ask("/cdn/x?_rsc=v%201", "").await;
    assert_eq!(cache_control(&other), NOT_SHARED);
    let changed = ask("/cdn/x?_rsc=v%201", "v 1").await;
    assert_ne!(changed.status().as_u16(), 200); // Inertia: load the document again.
    assert_eq!(cache_control(&changed), NOT_SHARED);
    // The app's own query is left.
    let filtered = ask("/cdn/x?a=1&_rsc=&b=%202", "").await;
    assert!(flight(&filtered).contains("for all?a=1&b=%202"));
    assert_eq!(cache_control(&filtered), NOT_SHARED);
    let own = visit!(app, "/cdn/x?_rsc=", "X-Rsc-Own" => "1");
    assert_eq!(cache_control(&own), NOT_SHARED);
}

#[laravel::test(app = app)]
async fn what_is_of_one_visitor_or_response_is_not_for_a_cdn(app: Application) {
    for what in ["gap", "nonce"] {
        for _ in 0..2 {
            let page = app.get(format!("/cdn/{what}")).await;
            assert_eq!(cache_control(&page), NOT_SHARED, "{what}");
        }
    }
    let gone = app.get("/cdn/gone").await;
    gone.assert_not_found();
    assert!(!cache_control(&gone).contains("s-maxage"));
    let on = app.get("/draft/on").await;
    let draft = app.get("/cdn/x").with_cookies_from(&on).await;
    assert_eq!(cache_control(&draft), NOT_SHARED);
    // While a newer one is being made here, the CDN soon asks again.
    app.get("/cdn/once").await;
    let old = app.get("/cdn/once").await;
    assert!(
        cache_control(&old).contains("s-maxage=1, "),
        "{}",
        cache_control(&old)
    );
}

/// Whoever comes first chooses nothing for the others.
#[laravel::test(app = app)]
async fn a_page_does_not_follow_what_the_first_visitor_accepts(app: Application) {
    let first = app
        .get("/cdn/accept")
        .header("Accept", "application/json")
        .header("X-Requested-With", "XMLHttpRequest")
        .await;
    assert!(
        first.text().contains("json false ajax false"),
        "{}",
        first.text()
    );
    assert_eq!(app.get("/cdn/accept").await.text(), first.text());
}

/// What stands for the nonce in the store is no word that a visitor could write.
#[laravel::test(app = app)]
async fn text_of_a_visitor_does_not_become_the_nonce(app: Application) {
    for _ in 0..2 {
        let page = app.get("/cdn/nonce").await;
        assert!(
            page.text().contains("from someone: rsc-stored-nonce"),
            "{}",
            page.text()
        );
    }
}

/// The router compares the address as it is written: `/docs/ne%77` is not the route `/docs/new`.
#[laravel::test(app = app)]
async fn a_page_never_has_the_place_of_another_route(app: Application) {
    app.get("/docs/ne%77")
        .await
        .assert_ok()
        .assert_header_missing("x-rsc-stored")
        .assert_see(" for ");
    app.get("/docs/new")
        .await
        .assert_header("x-rsc-stored", "made")
        .assert_dont_see(" for ");
}

/// Next.js's `ensureStatic`.
#[laravel::test(app = app)]
async fn a_static_page_says_what_waits_for_a_visitor(app: Application) {
    app.get("/static/fine")
        .await
        .assert_ok()
        .assert_header("x-rsc-stored", "made")
        .assert_see("the same for all");
    app.get("/static/visitor")
        .await
        .assert_internal_server_error()
        .assert_see("/static/visitor")
        .assert_see("Greeting");
}

/// Visitors are not to suffer from it.
#[laravel::test(app = in_production)]
async fn in_production_it_is_only_logged(app: Application) {
    app.get("/static/visitor")
        .await
        .assert_ok()
        .assert_see("who?");
}

/// Also when a visitor came first, whose request has stored the page with its gap.
#[laravel::test(app = in_production)]
async fn making_static_pages_fails_after_a_visit_too(app: Application) {
    drop(app);
    let app = with_photos_only_and(|route| {
        route.get("/always-static", always_static);
    });
    let error = store_pages(&app).await.unwrap_err().to_string();
    assert!(error.contains("Greeting"), "{error}");
    let page = app
        .get("/always-static")
        .header("Host", "shop.test")
        .header("X-Forwarded-Proto", "https")
        .await;
    page.assert_header("x-rsc-stored", "made");
    // It is stored in two forms, and `store_pages` asks for both.
    let page = visit!(app, "/always-static", "Host" => "shop.test", "X-Forwarded-Proto" => "https");
    page.assert_header("x-rsc-stored", "made");
    let error = store_pages(&app).await.unwrap_err().to_string();
    assert!(error.contains("Greeting"), "{error}");
}

/// `/names/ab` can be written in many ways, and each would take room.
#[laravel::test(app = app)]
async fn one_address_is_kept_once_however_it_is_written(app: Application) {
    app.get("/names/ab~%C3%A9")
        .await
        .assert_header("x-rsc-stored", "made");
    for same in ["/names/%61b~%C3%A9", "/names/a%62%7E%c3%a9"] {
        // Its links would have the odd address too.
        app.get(same).await.assert_header_missing("x-rsc-stored");
    }
    app.get("/names/ab~%C3%A9")
        .await
        .assert_header("x-rsc-stored", "hit");
    for usual in ["/names/o'neil(1)!", "/names/a@b:c", "/names/a%40b"] {
        app.get(usual).await.assert_header("x-rsc-stored", "made");
    }
    // This is another one.
    app.get("/names/a%2Fb")
        .await
        .assert_header("x-rsc-stored", "made");
    app.get("/names/a%252Fb")
        .await
        .assert_header("x-rsc-stored", "made");
}

/// Anyone can send these headers, and the CDN has one page for all.
#[laravel::test(app = app)]
async fn a_page_for_another_site_is_not_for_a_cdn(app: Application) {
    let own = app.get("/cdn/link").await;
    assert!(cache_control(&own).contains("s-maxage"));
    for (name, value) in [
        ("X-Forwarded-Host", "evil.test"),
        ("X-Forwarded-Proto", "https"),
        ("Host", "evil.test"),
    ] {
        for _ in 0..2 {
            let page = app.get("/cdn/link").header(name, value).await;
            assert_ne!(page.text(), own.text(), "{name}");
            assert_eq!(cache_control(&page), NOT_SHARED, "{name}");
        }
    }
}

/// A folder of this test, which is not there yet.
struct Folder(std::path::PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("inertia-rsc-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&folder);
        Self(folder)
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.0.join(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[stored_page]
async fn front(rsc: Rsc) -> Result<Page> {
    Ok(show(
        rsc.render(el("h1", (), "Front \"$h1000000\" \"/_image?"))
            .await?,
    ))
}

#[laravel::test(app = with_photos_only)]
async fn pages_become_files() {
    let app = with_photos_only_and(|route| {
        route.get("/", front);
        // Its function names the same addresses again.
        route.get("/pictures/{photo}", photo);
        route.get("/robots.txt", async || "User-agent: *");
    });
    let folder = Folder::new("files");
    // One in the cache is not for a file.
    store_pages(&app).await.unwrap();
    let paths = export_pages(&app, &folder.0, &["/robots.txt"]).await;
    assert_eq!(
        paths.unwrap(),
        ["/photos/1", "/photos/2", "/titles/één twee", "/"]
    );
    assert_eq!(folder.read("robots.txt"), "User-agent: *");
    assert!(folder.read("index.html").contains("Front"));
    for file in ["photos/1", "photos/2", "titles/één twee", "index"] {
        assert!(folder.read(&format!("{file}.html")).contains("as_file"));
        let visit: serde_json::Value =
            serde_json::from_str(&folder.read(&format!("{file}.json"))).unwrap();
        assert_eq!(visit["props"]["content"]["as_file"], true, "{file}");
        assert!(!visit["props"]["content"]["flight"]
            .as_str()
            .unwrap()
            .is_empty());
    }
    // And the one for a file is not in the cache.
    let page = visit!(app, "/photos/1", "Host" => "shop.test", "X-Forwarded-Proto" => "https");
    page.assert_header("x-rsc-stored", "hit");
    assert!(!page.text().contains("as_file"));

    let public = laravel::config().app.public_path("");
    let inside = export_pages(&app, public.join("a/site"), &[]).await;
    let inside = inside.unwrap_err().to_string();
    assert!(inside.contains("is in `public`"), "{inside}");

    let again = export_pages(&app, &folder.0, &[]).await.unwrap_err();
    assert!(again.to_string().contains("has files in it"), "{again}");
}

fn at_a_path(assets: &'static str) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("CACHE_STORE", "memory"),
            ("APP_URL", "https://name.test"),
            ("ASSET_URL", assets),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
        ])
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.prefix("/project").group(|route| {
                    route.get("/", front);
                    route.get("/about", front);
                    route.get("/sitemap.xml", async || {
                        inertia_rsc::Sitemap::new().url("/project/about")
                    });
                    route.get("/feed", async || "all");
                    route.get("/feed/atom.xml", async || "one");
                    // Only at this path: elsewhere the app has Laravel's own page.
                    route.fallback(async || {
                        let page = "<html><head><title>Lost</title></head></html>";
                        (
                            laravel::axum::http::StatusCode::NOT_FOUND,
                            laravel::axum::response::Html(page),
                        )
                    });
                });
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

#[laravel::test(app = with_photos_only)]
async fn files_for_a_host_that_has_the_site_at_a_path() {
    let app = at_a_path("/project");
    let folder = Folder::new("at-a-path");
    let paths = export_pages_under(&app, "project/", &folder.0, &["/project/sitemap.xml"]).await;
    assert_eq!(paths.unwrap(), ["/project", "/project/about"]);
    for (file, url) in [("index", "/project"), ("about", "/project/about")] {
        assert!(folder.read(&format!("{file}.html")).contains("Front"));
        let visit: serde_json::Value =
            serde_json::from_str(&folder.read(&format!("{file}.json"))).unwrap();
        assert_eq!(visit["url"], url);
        assert_eq!(visit["props"]["content"]["files_under"], "/project");
    }
    assert_eq!(
        folder.read("404.html"),
        "<html><head><title>Lost</title><meta name=\"inertia-rsc-files\" content=\"/project\"></head></html>"
    );
    let sitemap = folder.read("sitemap.xml");
    assert!(
        sitemap.contains("<loc>https://name.test/project/about</loc>"),
        "{sitemap}"
    );

    // Nothing is written when something would not be found there.
    let folder = Folder::new("at-another-path");
    for (assets, path, others, expected) in [
        ("", "/project", &[][..], "Set ASSET_URL=/project"),
        ("/other", "/project", &[], "Set ASSET_URL=/project"),
        (
            "https://name.test",
            "/project",
            &[],
            "Set ASSET_URL=/project",
        ),
        (
            "/project",
            "/project",
            &["/project"],
            "the address /project cannot be the name of a file",
        ),
        // Noticed before anything is written.
        (
            "/project",
            "/project",
            &["/project/about/"],
            "the address /project/about/ cannot be the name of a file",
        ),
        (
            "/project",
            "/project",
            &["/project/feed", "/project/feed/atom.xml"],
            "feed would be a file and a folder",
        ),
        ("/proj", "/proj", &[], "/project is not in /proj,"),
        (
            "https://cdn.test",
            "/project",
            &["/robots.txt"],
            "/robots.txt is not in /project,",
        ),
    ] {
        let error = export_pages_under(&at_a_path(assets), path, &folder.0, others).await;
        let error = error.unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
        assert!(!folder.0.exists());
    }
}

/// All of `public` would be copied into it, and so on.
#[cfg(unix)]
#[laravel::test(app = with_photos_only)]
async fn a_link_into_public_is_no_place_for_the_files() {
    let place = Folder::new("linked");
    let public = place.0.join("public");
    std::fs::create_dir_all(public.join("out")).unwrap();
    std::os::unix::fs::symlink(public.join("out"), place.0.join("link")).unwrap();
    let app = Application::configure()
        .for_testing(&place.0)
        .with_env(
            "APP_KEY",
            "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        )
        .create();
    for folder in ["link", "link/site"] {
        let inside = export_pages(&app, place.0.join(folder), &[]).await;
        let inside = inside.unwrap_err().to_string();
        assert!(inside.contains("is in `public`"), "{inside}");
    }
}

#[action]
async fn like(_cx: inertia_rsc::ActionContext) -> Result<()> {
    Ok(())
}

#[stored_page]
async fn only_words() -> Result<Page> {
    let words = r#""as_file":true"#;
    Ok(inertia::render("Plain", props! { words => words }))
}

#[stored_page]
async fn needs_the_app(
    rsc: Rsc,
    list: inertia_rsc::LongList<20>,
    request: laravel::http::Request,
) -> Result<Page> {
    let part = match request.path() {
        "/waits" => suspense("who?", Greeting()),
        "/breaks" => suspense("Loading", async {
            Err::<inertia_rsc::Node, _>(laravel::Error::msg("the database is gone"))
        }),
        "/acts" => el("form", inertia_rsc::Props::new().named("action", like), ()),
        _ => el("a", (), list.more(true)),
    };
    Ok(show(rsc.render(el("main", (), part)).await?))
}

#[laravel::test(app = with_photos_only)]
async fn a_page_that_needs_the_app_does_not_become_a_file() {
    type Routes = fn(&mut Router);
    let pages: [(Routes, &str); 7] = [
        (
            |route| {
                route.get("/waits", needs_the_app);
            },
            "Greeting",
        ),
        (
            |route| {
                route.get("/acts", needs_the_app);
            },
            "/acts cannot be a file, because it has an action",
        ),
        (
            |route| {
                route.get("/list", needs_the_app);
            },
            "/list cannot be a file, because a `LongList`",
        ),
        (
            |route| {
                route.get("/breaks", needs_the_app);
            },
            "the page /breaks was not written: a part of it failed",
        ),
        (
            |route| {
                route.get("/words", only_words);
            },
            "/words cannot be a file, because it has no server content",
        ),
        (
            |route| {
                route.get("/any/{one}", plain);
            },
            "the route /any/{one} have? Name them",
        ),
        (
            |route| {
                route.get("/fails", async || laravel::abort(500));
            },
            "/fails was not written: it has status 500",
        ),
    ];
    for (at, (routes, expected)) in pages.into_iter().enumerate() {
        let folder = Folder::new(&format!("needs-{at}"));
        let others: &[&str] = if at == 6 { &["/fails"] } else { &[] };
        let error = export_pages(&with_photos_only_and(routes), &folder.0, others).await;
        let error = error.unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
        assert!(
            !folder.0.exists(),
            "nothing is written of a site that is not whole"
        );
    }
}
