//! `inertia_rsc::testing`, for tests of an app's pages.

use std::time::Duration;

use inertia_rsc::rust_rsc::Value;
use inertia_rsc::rust_rsc::{
    client_with_children, el, fragment, lazy, list, suspense, RenderError,
};
use inertia_rsc::testing::show;
use inertia_rsc::{Node, Props};
use serde_json::json;

fn class(name: &str) -> Props {
    Props::new().with("className", name)
}

async fn reviews() -> Node {
    tokio::time::sleep(Duration::from_millis(20)).await;
    el(
        "ul",
        (),
        list(["Loud", "A classic"].map(|text| el("li", class("review long"), text))),
    )
}

fn page() -> Node {
    el(
        "main",
        (),
        (
            client_with_children("Head", (), el("title", (), "Heat")),
            el(
                "h1",
                Props::new().with("id", "top"),
                ("He", el("b", (), "at")),
            ),
            el("p", class("year"), 1995),
            client_with_children(
                "Link",
                Props::new().with("href", "/films").with("tabs", vec![1, 2]),
                "All films",
            ),
            suspense(el("p", (), "Loading reviews…"), async { reviews().await }),
        ),
    )
}

#[tokio::test]
async fn what_a_visitor_reads_at_first_and_later() {
    let page = show(page()).await.unwrap();
    assert_eq!(page.text(), "Heat 1995 All films Loud A classic");
    page.assert_see("A classic").assert_dont_see("Loading");
    let first = page.at_first();
    assert_eq!(first.text(), "Heat 1995 All films Loading reviews…");
    first.assert_dont_see("A classic");
    assert!(first.find_all("li").is_empty());
}

#[tokio::test]
async fn parts_by_their_name_class_or_id() {
    let page = show(page()).await.unwrap();
    assert_eq!(page.find("title").text(), "Heat");
    assert_eq!(page.find("#top").text(), "Heat");
    assert_eq!(page.find("li.review.long").text(), "Loud");
    assert_eq!(page.find_all(".review").len(), 2);
    assert!(page.find_all("li.year").is_empty());
    assert_eq!(page.find("main").find("Link").prop("href"), "/films");
    assert_eq!(page.find("Link").prop("tabs"), &json!([1, 2]));
    assert!(page.find("Link").prop("title").is_null());
}

#[tokio::test]
async fn props_that_are_markup_or_a_promise() {
    let later = lazy(async { Node::Data(Box::new(Value::json(&json!({ "revenue": 7 })))) });
    let props = Props::new()
        .with("stats", Value::Promise(Box::new(later)))
        .with("panel", el("em", (), "Open"));
    let page = show(fragment((client_with_children("Tabs", props, ()), "end")))
        .await
        .unwrap();
    assert_eq!(page.find("Tabs").prop("stats"), &json!({ "revenue": 7 }));
    assert_eq!(page.find("Tabs").find("em").text(), "Open");
}

#[tokio::test]
async fn slow_parts_run_at_the_same_time() {
    let slow = |_| suspense("wait", async { reviews().await });
    let start = std::time::Instant::now();
    show(list((0..20).map(slow))).await.unwrap();
    assert!(start.elapsed() < Duration::from_millis(300));
}

#[tokio::test]
async fn an_error_of_a_part_is_that_of_the_page() {
    let broken = || async { Err::<Node, _>(laravel::abort(404)) };
    let error = show(suspense("wait", broken())).await.unwrap_err();
    assert_eq!(
        laravel::http::IntoResponse::into_response(error).status(),
        404
    );
    let named = || async { Err::<Node, _>(RenderError::new("no database")) };
    let error = show(suspense("wait", named())).await.unwrap_err();
    assert!(error.to_string().contains("no database"), "{error}");
}

#[tokio::test]
#[should_panic(expected = "there is no `h2` in: Heat 1995")]
async fn a_part_that_is_not_there() {
    let _ = show(page()).await.unwrap().find("h2");
}

#[tokio::test]
#[should_panic(expected = "`Alien` is not in: Heat 1995")]
async fn a_text_that_is_not_there() {
    show(page()).await.unwrap().assert_see("Alien");
}
