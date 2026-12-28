//! `#[use_cache]`: Next.js's `'use cache'` on components and functions.
#![allow(non_snake_case)] // Components, as in an `.rsx` file.
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use inertia_rsc::rust_rsc::{
    client, el, fragment, list, render_to_string, suspense, text, Props, SuspenseNode, Value,
};
use inertia_rsc::{
    action, cache_life, cache_tag, cached, revalidate_tag, update_tag, use_cache, ActionContext,
    CacheLife, CacheProps, Node,
};
use laravel::testing::prelude::*;
use laravel::Result;
use serde::{Deserialize, Serialize};

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "testing"), ("CACHE_STORE", "memory")])
        .create()
}

/// Counts how often something is made. Tests run at the same time, so each has its own.
macro_rules! counter {
    ($name:ident) => {
        static $name: AtomicU32 = AtomicU32::new(0);
    };
}
fn next(counter: &AtomicU32) -> u32 {
    counter.fetch_add(1, Ordering::SeqCst) + 1
}
fn count(counter: &AtomicU32) -> u32 {
    counter.load(Ordering::SeqCst)
}
async fn until(counter: &AtomicU32, times: u32) {
    for _ in 0..200 {
        if count(counter) >= times {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(count(counter), times);
    tokio::time::sleep(Duration::from_millis(20)).await; // It is stored after that.
}
async fn html(node: Node) -> String {
    render_to_string(node).await
}

#[laravel::test(app = app)]
async fn the_arguments_are_the_key(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn double(number: u32, name: String) -> Result<String> {
        next(&MADE);
        Ok(format!("{name} {}", number * 2))
    }
    assert_eq!(double(1, "a".into()).await.unwrap(), "a 2");
    assert_eq!(double(1, "a".into()).await.unwrap(), "a 2");
    assert_eq!(count(&MADE), 1);
    assert_eq!(double(2, "a".into()).await.unwrap(), "a 4");
    assert_eq!(double(2, "b".into()).await.unwrap(), "b 4");
    assert_eq!(count(&MADE), 3);
}

#[laravel::test(app = app)]
async fn two_functions_do_not_share(_app: Application) {
    #[use_cache]
    async fn one() -> Result<u32> {
        Ok(1)
    }
    mod other {
        #[super::use_cache]
        pub async fn one() -> super::Result<u32> {
            Ok(2)
        }
    }
    assert_eq!((one().await.unwrap(), other::one().await.unwrap()), (1, 2));
}

#[derive(Serialize)]
struct CardProps {
    id: u32,
    label: &'static str,
}

#[laravel::test(app = app)]
async fn a_component_is_cached_by_its_props(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn Card(CardProps { id, label }: CardProps) -> Result<Node> {
        next(&MADE);
        Ok(el("p", Props::new().with("id", id), label))
    }
    let show = |id, label| async move { html(Card(CardProps { id, label }).await.unwrap()).await };
    let first = show(1, "Heat").await;
    assert_eq!(first, show(1, "Heat").await);
    assert_eq!(count(&MADE), 1);
    assert_ne!(first, show(2, "Heat").await);
    assert_ne!(first, show(1, "Alien").await);
    assert_eq!(count(&MADE), 3);
}

#[action]
async fn save(_cx: ActionContext, _id: u32, _text: String) -> Result<()> {
    Ok(())
}

/// A boundary with nothing to wait for.
fn ready(fallback: Node, content: Node) -> Node {
    Node::Suspense(Box::new(SuspenseNode {
        key: None,
        fallback,
        content,
    }))
}

/// Every kind of content, and values that JSON has no place for.
fn everything(slow: bool) -> Node {
    let mut nested = Props::new();
    nested.insert("deep", Value::from(vec![1.5, 0.1 + 0.2, f64::NAN]));
    nested.insert("none", Value::Undefined);
    let numbers = [-0.0, f64::INFINITY, f64::NEG_INFINITY, 1e300, 12.0];
    let props = Props::new()
        .with("nested", nested)
        .with("numbers", Value::from(numbers))
        .with("big", i64::MAX)
        .with("yes", true)
        .with("null", ())
        .with("icon", el("i", (), "$x"))
        .with("save", save.bind(7));
    fragment((
        text("$5 & <b> \"é\""),
        list([
            el("li", Props::new().with("key", "a"), 1),
            el("li", (), 0.1 + 0.2),
        ]),
        client("Card", props).fallback("wait").key("k"),
        if slow {
            suspense(el("p", (), "slow"), async {
                tokio::task::yield_now().await;
                suspense("inner", async { text("done") })
            })
        } else {
            ready(el("p", (), "slow"), ready("inner".into(), text("done")))
        },
        Node::Empty,
        f64::NAN,
    ))
}

#[laravel::test(app = app)]
async fn cached_content_is_what_was_made(_app: Application) {
    #[use_cache]
    async fn Everything() -> Result<Node> {
        Ok(everything(true))
    }
    // The slow parts are in their place, so there is nothing left to wait for.
    let expected = html(everything(false)).await;
    for _ in 0..2 {
        assert_eq!(html(Everything().await.unwrap()).await, expected);
    }
}

#[derive(CacheProps)]
struct PanelProps {
    title: String,
    children: Node,
}

/// As in Next.js: what is inside is passed through, and is made each time.
#[laravel::test(app = app)]
async fn children_are_not_cached(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn Panel(props: PanelProps) -> Result<Node> {
        next(&MADE);
        Ok(el(
            "section",
            (),
            (el("h2", (), props.title), props.children),
        ))
    }
    let show = |title: &str, children: Node| {
        let title = title.to_owned();
        async move { html(Panel(PanelProps { title, children }).await.unwrap()).await }
    };
    let ann = show("Hello", el("p", (), "Ann")).await;
    let bob = show("Hello", suspense("wait", async { text("Bob") })).await;
    assert_eq!(count(&MADE), 1);
    assert!(ann.contains("Hello") && ann.contains("Ann"), "{ann}");
    assert!(bob.contains("Hello") && bob.contains("Bob"), "{bob}");
    assert!(!bob.contains("Ann"), "{bob}");
    assert!(show("Bye", "x".into()).await.contains("Bye"));
    assert_eq!(count(&MADE), 2);
}

#[laravel::test(app = app)]
async fn children_go_through_two_cached_components(_app: Application) {
    #[use_cache]
    async fn Inner(props: PanelProps) -> Result<Node> {
        Ok(el("b", (), (props.title, props.children)))
    }
    #[use_cache]
    async fn Outer(props: PanelProps) -> Result<Node> {
        let children = el("i", (), props.children);
        let title = "in".to_owned();
        Ok(el(
            "div",
            (),
            (props.title, Inner(PanelProps { title, children }).await?),
        ))
    }
    for name in ["Ann", "Bob"] {
        let children = text(name);
        let title = "out".to_owned();
        let shown = html(Outer(PanelProps { title, children }).await.unwrap()).await;
        assert_eq!(
            shown,
            format!("0:[\"$\",\"div\",null,{{\"children\":[\"out\",[\"$\",\"b\",null,{{\"children\":[\"in\",[\"$\",\"i\",null,{{\"children\":\"{name}\"}}]]}}]]}}]\n")
        );
    }
}

/// An action that is passed on belongs to the key, with its bound arguments.
#[laravel::test(app = app)]
async fn an_action_is_part_of_the_key(_app: Application) {
    #[use_cache]
    async fn id(action: inertia_rsc::Action<fn(String) -> Result<()>>) -> Result<Node> {
        Ok(el("form", Props::new().with("action", action), ()))
    }
    let one = html(id(save.bind(1)).await.unwrap()).await;
    assert_eq!(one, html(id(save.bind(1)).await.unwrap()).await);
    assert_ne!(one, html(id(save.bind(2)).await.unwrap()).await);
}

#[laravel::test(app = app)]
async fn tags_expire_a_component(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn Film(id: u32) -> Result<u32> {
        cache_tag(format!("film:{id}"));
        cache_tag("films");
        Ok(next(&MADE))
    }
    assert_eq!((Film(1).await.unwrap(), Film(2).await.unwrap()), (1, 2));
    update_tag("film:1").await.unwrap();
    assert_eq!((Film(1).await.unwrap(), Film(2).await.unwrap()), (3, 2));
    revalidate_tag("films").await.unwrap();
    assert_eq!(Film(2).await.unwrap(), 2);
    until(&MADE, 4).await;
    assert_eq!(Film(2).await.unwrap(), 4);
}

/// The page is refreshed right after an action. What it makes then must be kept, also when
/// the clock has not moved.
#[laravel::test(app = app)]
async fn what_is_made_right_after_an_update_is_kept(app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn film() -> Result<u32> {
        cache_tag("films");
        Ok(next(&MADE))
    }
    app.freeze_time();
    film().await.unwrap();
    for _ in 0..3 {
        update_tag("films").await.unwrap();
        let made = film().await.unwrap();
        assert_eq!(film().await.unwrap(), made);
    }
    assert_eq!(count(&MADE), 4);
}

/// The tag is only named after the data was read and changed.
#[laravel::test(app = app)]
async fn an_update_before_the_tag_is_named_is_not_lost(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn film() -> Result<u32> {
        let made = next(&MADE);
        if made == 1 {
            update_tag("films").await?;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
        cache_tag("films");
        Ok(made)
    }
    assert_eq!(film().await.unwrap(), 1);
    assert_eq!(film().await.unwrap(), 2);
    assert_eq!(film().await.unwrap(), 2);
}

/// A component shows the data of others, so their tags are its tags.
#[laravel::test(app = app)]
async fn the_tags_of_cached_data_count_for_the_component(_app: Application) {
    counter!(DATA);
    async fn data() -> Result<u32> {
        cached("the-data", ["films"], 1.hour(), async || Ok(next(&DATA))).await
    }
    #[use_cache]
    async fn Slow() -> Result<Node> {
        Ok(suspense("wait", async {
            data().await.map(|n| text(n.to_string()))
        }))
    }
    #[use_cache]
    async fn Page() -> Result<Node> {
        Ok(el("p", (), Slow().await?))
    }
    let show = || async { html(Page().await.unwrap()).await };
    let first = show().await;
    assert_eq!(first, show().await);
    update_tag("films").await.unwrap();
    let second = show().await;
    assert_ne!(first, second);
    // All of it is made again at once, in the background.
    revalidate_tag("films").await.unwrap();
    assert_eq!(second, show().await);
    until(&DATA, 3).await;
    assert_ne!(second, show().await);
    assert_eq!(count(&DATA), 3);
}

#[laravel::test(app = app)]
async fn cache_life_has_two_times(app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn made() -> Result<u32> {
        cache_life(CacheLife::new(1.minute(), 1.hour()));
        Ok(next(&MADE))
    }
    assert_eq!(made().await.unwrap(), 1);
    app.travel(2.minutes());
    assert_eq!(made().await.unwrap(), 1, "old, but nobody waits");
    until(&MADE, 2).await;
    assert_eq!(made().await.unwrap(), 2);
    app.travel(2.hours());
    assert_eq!(made().await.unwrap(), 3, "too old to show");
}

#[laravel::test(app = app)]
async fn one_time_means_until_then(app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn made() -> Result<u32> {
        cache_life(10.minutes());
        Ok(next(&MADE))
    }
    made().await.unwrap();
    app.travel(9.minutes());
    assert_eq!(made().await.unwrap(), 1);
    app.travel(2.minutes());
    assert_eq!(made().await.unwrap(), 2);
}

/// As in Next.js: without a time of its own it does not outlive what it shows.
#[laravel::test(app = app)]
async fn the_shortest_time_counts_unless_the_component_has_one(app: Application) {
    #[use_cache]
    async fn inner(made: bool) -> Result<u32> {
        let _ = made;
        cache_life(1.minute());
        Ok(1)
    }
    counter!(WITHOUT);
    #[use_cache]
    async fn without() -> Result<u32> {
        inner(true).await?;
        Ok(next(&WITHOUT))
    }
    counter!(WITH);
    #[use_cache]
    async fn with() -> Result<u32> {
        cache_life(CacheLife::HOURS);
        inner(false).await?;
        Ok(next(&WITH))
    }
    assert_eq!((without().await.unwrap(), with().await.unwrap()), (1, 1));
    app.travel(2.minutes());
    assert_eq!((without().await.unwrap(), with().await.unwrap()), (2, 1));
}

#[laravel::test(app = app)]
async fn a_failure_in_a_slow_part_is_not_cached(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn Broken() -> Result<Node> {
        Ok(suspense("wait", async {
            if next(&MADE) == 1 {
                return Err(laravel::abort(404));
            }
            Ok(text("fine"))
        }))
    }
    assert_eq!(Broken().await.unwrap_err().status().as_u16(), 404);
    assert!(html(Broken().await.unwrap()).await.contains("fine"));
}

/// Text depends on the language through `lang::get!`, which no argument shows.
#[laravel::test(app = app)]
async fn each_language_has_its_own(_app: Application) {
    #[use_cache]
    async fn language() -> Result<String> {
        Ok(laravel::lang::locale())
    }
    for name in ["nl", "ar", "nl"] {
        laravel::lang::set_locale(name);
        assert_eq!(language().await.unwrap(), name);
    }
}

/// Comments on comments. JSON is read to a depth of 128.
#[laravel::test(app = app)]
async fn deep_content_and_data_can_be_cached(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn Deep() -> Result<Node> {
        next(&MADE);
        Ok((0..200).fold(text("deepest"), |inside, _| el("div", (), inside)))
    }
    let first = html(Deep().await.unwrap()).await;
    assert_eq!(first.matches("\"div\"").count(), 200);
    assert_eq!(html(Deep().await.unwrap()).await, first);
    assert_eq!(count(&MADE), 1);

    // Data goes through serde, which has the limit. It is made each time, and no error.
    #[use_cache]
    async fn deep() -> Result<serde_json::Value> {
        Ok((0..200).fold(serde_json::Value::Null, |inside, _| {
            serde_json::json!([inside])
        }))
    }
    assert_eq!(deep().await.unwrap(), deep().await.unwrap());
}

/// JSON writes all of these as `null`.
#[laravel::test(app = app)]
async fn numbers_that_json_does_not_have_are_different_keys(_app: Application) {
    #[use_cache]
    async fn at_most(price: Option<f64>) -> Result<String> {
        Ok(format!("{price:?}"))
    }
    let all = [
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
        Some(1.0),
    ];
    for price in all {
        assert_eq!(at_most(price).await.unwrap(), format!("{price:?}"));
    }
}

/// The order in a `HashMap` is another one each time.
#[laravel::test(app = app)]
async fn the_order_in_a_map_does_not_matter(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn made(filters: std::collections::HashMap<String, u32>) -> Result<usize> {
        next(&MADE);
        Ok(filters.len())
    }
    for _ in 0..10 {
        let filters = (0..20).map(|number| (number.to_string(), number)).collect();
        assert_eq!(made(filters).await.unwrap(), 20);
    }
    assert_eq!(count(&MADE), 1);
}

/// Texts cannot imitate another list of arguments.
#[laravel::test(app = app)]
async fn arguments_cannot_run_into_each_other(_app: Application) {
    #[derive(Clone, Debug, Serialize)]
    enum Choice {
        One(String),
        Two { text: String },
        Three,
    }
    #[use_cache]
    async fn shown(a: String, b: Vec<Choice>) -> Result<String> {
        Ok(format!("{a:?} {b:?}"))
    }
    let one = |text: &str| Choice::One(text.into());
    let two = |text: &str| Choice::Two { text: text.into() };
    let lists = [
        vec![],
        vec![one("x"), one("y")],
        vec![one("x\",\"y")],
        vec![one("x")],
        vec![two("x")],
        vec![Choice::Three],
    ];
    for a in ["", "x", "\"", "\\", "],["] {
        for b in &lists {
            let expected = format!("{a:?} {b:?}");
            assert_eq!(shown(a.into(), b.clone()).await.unwrap(), expected);
        }
    }
}

/// Reads for a tag itself, and then uses something cached that is newer.
#[laravel::test(app = app)]
async fn an_update_between_two_reads_is_not_lost(_app: Application) {
    #[use_cache]
    async fn inner(by: String) -> Result<u32> {
        let _ = by;
        cache_tag("films");
        Ok(0)
    }
    counter!(FIRST);
    #[use_cache]
    async fn named_first() -> Result<u32> {
        cache_tag("films");
        let made = next(&FIRST);
        if made == 1 {
            update_tag("films").await?;
        }
        inner("first".into()).await?;
        Ok(made)
    }
    counter!(LAST);
    #[use_cache]
    async fn named_last() -> Result<u32> {
        let made = next(&LAST);
        if made == 1 {
            update_tag("films").await?;
        }
        inner("last".into()).await?;
        cache_tag("films");
        Ok(made)
    }
    assert_eq!(named_first().await.unwrap(), 1);
    assert_eq!(named_first().await.unwrap(), 2);
    assert_eq!(named_first().await.unwrap(), 2);
    assert_eq!(named_last().await.unwrap(), 1);
    assert_eq!(named_last().await.unwrap(), 2);
    assert_eq!(named_last().await.unwrap(), 2);
}

/// A token of one visitor in the cache would be sent to all others.
#[laravel::test(app = app_with_route)]
async fn the_csrf_token_is_not_cached(app: Application) {
    app.get("/uncached").await.assert_ok();
    app.get("/cached").await.assert_server_error();
}
async fn token() -> Result<String> {
    laravel::session::csrf_token().map(|token| format!("token={token}"))
}
#[use_cache]
async fn cached_token() -> Result<String> {
    token().await
}
fn app_with_route() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            ("SESSION_DRIVER", "memory"),
        ])
        .with_routing(|routing, _| {
            routing.web(|route: &mut laravel::routing::Router| {
                route.get("/uncached", token);
                route.get("/cached", cached_token);
            });
        })
        .create()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Film {
    title: String,
}

#[laravel::test(app = app)]
async fn data_of_any_type_can_be_cached(_app: Application) {
    #[use_cache]
    async fn films(genre: Option<String>) -> Result<Vec<Film>> {
        let title = genre.unwrap_or_default();
        Ok(vec![Film { title }])
    }
    for _ in 0..2 {
        let found = films(Some("drama".into())).await.unwrap();
        assert_eq!(found[0].title, "drama");
    }
}

#[tokio::test]
#[should_panic(expected = "#[use_cache]")]
async fn a_tag_outside_a_cached_function_is_an_error() {
    cache_tag("films");
}

/// Laravel's helpers know it without an argument, so nothing else can notice it.
#[laravel::test(app = app)]
async fn what_belongs_to_the_request_is_shown_but_not_kept(_app: Application) {
    counter!(MADE);
    fn email() -> String {
        laravel::context::get("email").unwrap_or_default()
    }
    #[use_cache]
    async fn Greeting() -> Result<Node> {
        next(&MADE);
        Ok(el("p", (), email()))
    }
    #[use_cache]
    async fn around() -> Result<String> {
        Ok(html(Greeting().await?).await)
    }
    laravel::context::add("email", "ada@example.com");
    assert!(html(Greeting().await.unwrap()).await.contains("ada@"));
    assert!(around().await.unwrap().contains("ada@"));
    laravel::context::add("email", "bob@example.com");
    assert!(html(Greeting().await.unwrap()).await.contains("bob@"));
    assert!(around().await.unwrap().contains("bob@"));
    assert_eq!(count(&MADE), 4);
}

#[laravel::test(app = app)]
async fn what_was_passed_in_may_be_in_the_context_too(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn greeting(email: String) -> Result<String> {
        next(&MADE);
        Ok(format!("Hello {email}"))
    }
    laravel::context::add("email", "ada@example.com");
    for _ in 0..2 {
        greeting("ada@example.com".into()).await.unwrap();
    }
    assert_eq!(count(&MADE), 1);
}

/// `id` 7 or `plan` "pro" is in many texts by chance.
#[laravel::test(app = app)]
async fn short_values_in_the_context_are_not_looked_for(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn page() -> Result<String> {
        next(&MADE);
        Ok("7 products".into())
    }
    laravel::context::add("user", 7);
    laravel::context::add("plan", "pro");
    for _ in 0..2 {
        page().await.unwrap();
    }
    assert_eq!(count(&MADE), 1);
}

#[laravel::test(app = app)]
async fn a_nonce_of_one_response_is_not_kept(_app: Application) {
    counter!(MADE);
    fn nonce() -> String {
        laravel::view::csp_nonce().unwrap_or_default()
    }
    #[use_cache]
    async fn script() -> Result<String> {
        next(&MADE);
        Ok(nonce())
    }
    laravel::view::use_csp_nonce("first-nonce-of-this-page");
    script().await.unwrap();
    script().await.unwrap();
    assert_eq!(count(&MADE), 2);
}

/// A promise that comes from the cache is still one: the component calls `use` on it.
#[laravel::test(app = app)]
async fn a_promise_in_a_cached_component_stays_a_promise(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn Chart() -> Result<Node> {
        next(&MADE);
        let later = inertia_rsc::props::promise(
            inertia_rsc::later!(async {
                tokio::time::sleep(Duration::from_millis(5)).await;
                Ok::<_, laravel::Error>(4.5)
            }),
            |value| Value::Object(Props::new().with("$score", value)),
        );
        Ok(client("Chart", Props::new().with("score", later)))
    }
    for _ in 0..2 {
        let flight = html(Chart().await.unwrap()).await;
        assert!(flight.contains(r#"{"score":"$@3"}"#), "{flight}");
        assert!(flight.contains("\n3:{\"$score\":4.5}\n"), "{flight}");
    }
    assert_eq!(count(&MADE), 1);
}

#[laravel::test(app = app)]
async fn a_promise_that_fails_is_not_cached(_app: Application) {
    #[use_cache]
    async fn Chart() -> Result<Node> {
        let later = inertia_rsc::props::promise(
            inertia_rsc::later!(async { Err::<f64, _>(laravel::abort(404)) }),
            Value::from,
        );
        Ok(client("Chart", Props::new().with("score", later)))
    }
    assert_eq!(Chart().await.unwrap_err().status(), 404);
}

#[laravel::test(app = app)]
async fn what_is_in_the_key_of_cached_was_passed_in(_app: Application) {
    counter!(MADE);
    laravel::context::add("email", "ada@example.com");
    for _ in 0..2 {
        let life = Duration::from_secs(60);
        cached("greeting:ada@example.com", ["x"], life, async || {
            next(&MADE);
            Ok("Hello ada@example.com".to_owned())
        })
        .await
        .unwrap();
    }
    assert_eq!(count(&MADE), 1);
}

fn with_two_stores() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "testing"), ("CACHE_STORE", "memory")])
        .with_config(|config, _| {
            let memory = laravel::config::cache::StoreConfig::Memory;
            config.cache.stores.insert("second".into(), memory);
        })
        .with_routing(|routing, _| {
            routing.web(|route: &mut laravel::routing::Router| {
                route.get("/basket", basket);
                route.get("/in-public", in_public);
            });
        })
        .create()
}

static BASKETS: AtomicU32 = AtomicU32::new(0);
#[use_cache(private)]
async fn items(kind: String) -> Result<String> {
    Ok(format!("{kind} {}", next(&BASKETS)))
}
async fn basket() -> Result<String> {
    items("shoes".into()).await
}
async fn in_public() -> Result<String> {
    #[use_cache]
    async fn all() -> Result<String> {
        items("hats".into()).await
    }
    all().await
}

/// Next.js's `'use cache: private'`.
#[laravel::test(app = with_two_stores)]
async fn a_private_result_is_of_one_visitor(app: Application) {
    let first = app.get("/basket").await;
    first.assert_see("shoes 1");
    app.get("/basket")
        .with_cookies_from(&first)
        .await
        .assert_see("shoes 1");
    let other = app.get("/basket").await;
    other.assert_see("shoes 2");
    app.get("/basket")
        .with_cookies_from(&first)
        .await
        .assert_see("shoes 1");
    app.get("/in-public")
        .with_cookies_from(&first)
        .await
        .assert_server_error();
    // Without a session there is nobody to keep it for.
    app.scope(async || {
        assert_eq!(items("a".into()).await.unwrap(), "a 3");
        assert_eq!(items("a".into()).await.unwrap(), "a 4");
    })
    .await;
}

/// Next.js's `'use cache: remote'` and `cacheHandlers`.
#[laravel::test(app = with_two_stores)]
async fn a_result_can_be_in_another_store(_app: Application) {
    counter!(MADE);
    #[use_cache(store = "second")]
    async fn slow(id: u32) -> Result<u32> {
        cache_tag("slow");
        Ok(id * 10 + next(&MADE))
    }
    assert_eq!((slow(1).await.unwrap(), slow(1).await.unwrap()), (11, 11));
    laravel::cache::store("second")
        .unwrap()
        .flush()
        .await
        .unwrap();
    assert_eq!(slow(1).await.unwrap(), 12);
    update_tag("slow").await.unwrap();
    assert_eq!(slow(1).await.unwrap(), 13);

    #[use_cache(store = "nowhere")]
    async fn lost() -> Result<u32> {
        Ok(1)
    }
    assert!(lost().await.unwrap_err().to_string().contains("nowhere"));
}
