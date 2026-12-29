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

#[tokio::test]
async fn spaces_are_the_same_in_the_page_and_in_what_is_looked_for() {
    let page = show(el("p", (), "Kasteel\u{a0}12")).await.unwrap();
    page.assert_see("Kasteel\u{a0}12").assert_see("Kasteel 12");
    let wrong = std::panic::catch_unwind(|| {
        page.assert_dont_see("Kasteel\u{a0}12");
    });
    assert!(wrong.is_err());
}

#[tokio::test]
async fn html_that_the_app_writes_itself() {
    let html = |html: &str| {
        let inner = Props::new().with("__html", html);
        show(el(
            "div",
            Props::new().with("dangerouslySetInnerHTML", inner),
            (),
        ))
    };
    let page = html("<!-- no --><p title=\"a > b\">Fish &amp; <b>chi</b>ps</p><p>3 &lt; 4 &#8364;&#x20AC; R&D</p><script>if (a < b) no()</script>end");
    assert_eq!(page.await.unwrap().text(), "Fish & chips 3 < 4 €€ R&D end");
    for odd in [
        "<",
        "a <",
        "<p",
        "<!--",
        "<script>é",
        "&",
        "&#xD800;",
        "1 < 2",
        "<p title='",
    ] {
        let _ = html(odd).await.unwrap().text();
    }
    assert_eq!(html("1 < 2").await.unwrap().text(), "1 < 2");
}

#[tokio::test]
async fn markup_deep_in_props() {
    let tab = Props::new()
        .with("name", "Seats")
        .with("body", el("em", (), "120 left"));
    let later = lazy(async {
        tokio::time::sleep(Duration::from_millis(5)).await;
        Node::Data(Box::new(Value::Node(el("i", (), "Later"))))
    });
    let props = Props::new()
        .with("tabs", vec![Value::Object(tab)])
        .with("label", el("b", (), "Venue"))
        .with("more", Value::Promise(Box::new(later)));
    let page = show(client_with_children("Tabs", props, ())).await.unwrap();
    page.assert_see("120 left")
        .assert_see("Venue")
        .assert_see("Later");
    page.at_first().assert_dont_see("Later");
    let tabs = page.find("Tabs");
    assert_eq!(tabs.prop("label"), "Venue");
    assert_eq!(
        tabs.prop("tabs"),
        &json!([{ "name": "Seats", "body": "120 left" }])
    );
    assert_eq!(page.find("Tabs em").text(), "120 left");
}

#[tokio::test]
async fn elements_inside_others_and_one_of_several() {
    let item = |id: &str| {
        el(
            "li",
            Props::new()
                .with("id", id)
                .with("className", "md:flex w-1/2"),
            id,
        )
    };
    let page = show(el(
        "main",
        (),
        (el("ul", (), item("a")), el("ol", (), item("b"))),
    ))
    .await
    .unwrap();
    assert_eq!(page.find("main ol li").text(), "b");
    assert_eq!(page.find("li#b.md:flex").text(), "b");
    assert_eq!(page.find_all("ul li, ol li, li").len(), 2);
    assert!(page.find_all("ul ol, #c, li.w-1").is_empty());
    for other in [
        "ul > li",
        "li:first-child",
        ".flex:hover",
        "a[href]",
        "*",
        "",
        "li,",
        "#a#b",
        ".",
        ".a:only-of-type",
        ".a::before",
        ".a:focus-visible",
    ] {
        let found = std::panic::catch_unwind(|| page.find_all(other).len());
        assert!(found.is_err(), "`{other}` finds nothing, without a word");
    }
}

#[tokio::test]
async fn a_client_component_that_waits_for_its_promise() {
    let similar = |slow: u64| {
        let later = lazy(async move {
            if slow > 0 {
                tokio::time::sleep(Duration::from_millis(slow)).await;
            }
            Node::Data(Box::new(Value::Int(7)))
        });
        let props = Props::new().with("films", Value::Promise(Box::new(later)));
        suspense("Looking…", async move {
            client_with_children("Similar", props, "films")
        })
    };
    let slow = show(similar(5)).await.unwrap();
    assert_eq!(slow.at_first().text(), "Looking…");
    assert_eq!(slow.find("Similar").prop("films"), 7);
    let quick = show(similar(0)).await.unwrap();
    assert_eq!(quick.at_first().text(), "films");
    // Without a `<Suspense>` of the app, only that component waits, and nothing is in its place.
    let later = lazy(async {
        tokio::time::sleep(Duration::from_millis(5)).await;
        Node::Data(Box::new(Value::Int(7)))
    });
    let props = Props::new().with("films", Value::Promise(Box::new(later)));
    let alone = client_with_children("Similar", props, "films");
    let page = show(el("main", (), ("Heat ", alone))).await.unwrap();
    assert_eq!(page.at_first().text(), "Heat");
    assert_eq!(page.text(), "Heat films");
}

/// A fast database may answer before it is asked. Whether that happens differs from one run to the next.
#[tokio::test]
async fn a_part_with_an_early_answer_is_still_slow() {
    let (database, answer) = tokio::sync::oneshot::channel();
    database.send("Heat").unwrap();
    let part = suspense("Looking…", async { el("p", (), answer.await.unwrap()) });
    let page = show(part).await.unwrap();
    assert_eq!(page.at_first().text(), "Looking…");
    assert_eq!(page.text(), "Heat");
}

#[tokio::test]
async fn a_part_that_does_not_wait_is_there_at_first() {
    let quick = suspense("Loading", async { el("p", (), "Ready") });
    let page = show(quick).await.unwrap();
    assert_eq!(page.at_first().text(), "Ready");
}

#[tokio::test]
async fn the_text_is_that_of_the_browser() {
    let hidden = Props::new().with("hidden", true);
    let shown = Props::new().with("hidden", false);
    let page = el(
        "main",
        (),
        (
            el(
                "p",
                (),
                (
                    el("time", (), "18:00"),
                    ". ",
                    client_with_children("Price", (), "12"),
                    "!",
                ),
            ),
            el("p", hidden, "Secret"),
            el("noscript", (), "No scripts"),
            el("p", shown, "Open"),
            el(
                "p",
                (),
                list([1e21, 1.5e-7, f64::NEG_INFINITY, -0.0, 0.1].map(|n| el("i", (), (n, " ")))),
            ),
        ),
    );
    let page = show(page).await.unwrap();
    assert_eq!(page.text(), "18:00. 12! Open 1e+21 1.5e-7 -Infinity 0 0.1");
    let props = Props::new().with("price", 12.0).with("half", 0.5);
    let price = show(client_with_children("Price", props, ()))
        .await
        .unwrap();
    assert_eq!(price.find("Price").prop("price"), &json!(12));
    assert_eq!(price.find("Price").prop("half"), &json!(0.5));
}
