//! `#[page_query]`: what `href` writes, Laravel reads back.
use inertia_rsc::page_query;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use serde::{Deserialize, Serialize};

#[inertia_rsc::typescript]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
enum Order {
    Title,
    BestRated,
}

#[page_query("/films/{film}/reviews")]
#[derive(Clone, Debug, PartialEq)]
struct Filters {
    #[default]
    text: String,
    #[default = "nl".into()]
    language: String,
    #[default = 1]
    #[validate(min_value(1))]
    page: u32,
    #[default = true]
    spoilers: bool,
    #[default]
    tags: Vec<String>,
    #[default]
    stars: Vec<u8>,
    #[default = Order::Title]
    order: Order,
    then: Option<Order>,
    longer_than: Option<f32>,
}

async fn read(Params(film): Params<String>, Query(filters): Query<Filters>) -> String {
    format!("{film} {filters:?}")
}

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "testing")])
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/films/{film}/reviews", read);
            });
        })
        .create()
}

#[test]
fn the_default_is_what_laravel_reads_from_an_empty_address() {
    let filters = Filters::default();
    assert_eq!((filters.page, filters.spoilers), (1, true));
    assert_eq!((filters.language.as_str(), filters.then), ("nl", None));
}

#[test]
fn only_what_differs_from_the_default_is_in_the_address() {
    assert_eq!(Filters::default().href(7), "/films/7/reviews");
    let second = Filters {
        page: 2,
        order: Order::BestRated,
        ..Default::default()
    };
    assert_eq!(
        second.href("a/b é"),
        "/films/a%2Fb%20%C3%A9/reviews?page=2&order=best_rated"
    );
}

#[laravel::test(app = app)]
async fn a_wrong_value_is_the_default(app: Application) {
    let address =
        "/films/7/reviews?page=0&spoilers=maybe&order=worst&then=&longer_than=long&other=1";
    let response = app.get(address).await;
    assert_eq!(response.text(), format!("7 {:?}", Filters::default()));
}

/// As the test of `href` in `js/test/addresses.test.mjs` has them.
#[laravel::test(app = app)]
async fn laravel_reads_what_typescript_writes(app: Application) {
    let address = "/films/a%2Fb%20%24%26/reviews?page=2&spoilers=false&text=Tom+%26+Jerry+%2B+%C3%A9&tags%5B%5D=a+b&tags%5B%5D=c%2Cd";
    let expected = Filters {
        page: 2,
        spoilers: false,
        text: "Tom & Jerry + é".into(),
        tags: vec!["a b".into(), "c,d".into()],
        ..Default::default()
    };
    let response = app.get(address).await;
    assert_eq!(response.text(), format!("a/b $& {expected:?}"));
}

/// Laravel reads `language=` as the default, so an address cannot say "no language".
#[test]
fn a_blank_value_is_left_out() {
    let blank = Filters {
        language: String::new(),
        ..Default::default()
    };
    assert_eq!(blank.href(7), "/films/7/reviews");
}

#[laravel::test(app = app)]
async fn laravel_reads_what_href_writes(app: Application) {
    let all = Filters {
        text: "Tom & Jerry + 50% = a b? #1 é/\"'[]".into(),
        language: "en".into(),
        page: 12,
        spoilers: false,
        tags: vec!["a b".into(), "c,d".into(), "e&f=g".into()],
        stars: vec![5, 4],
        order: Order::BestRated,
        then: Some(Order::Title),
        longer_than: Some(0.1),
    };
    let one = Filters {
        tags: vec!["only".into()],
        longer_than: Some(-3.0),
        ..Default::default()
    };
    for filters in [Filters::default(), all, one] {
        let address = filters.href("a/b é?");
        let response = app.get(&address).await;
        assert_eq!(response.text(), format!("a/b é? {filters:?}"), "{address}");
    }
}
