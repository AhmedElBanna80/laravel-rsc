use laravel::db;
use laravel::testing::prelude::*;

use inertia_rsc::testing;
use laravel::ai::Agent;

use crate::actions::{self, ReviewState};
use crate::ask::{Guide, LONGEST};
use crate::data::{self, Score, Sort};
use crate::{pages, seeder};

fn app() -> Application {
    with_cache("memory")
}
fn app_with_database_cache() -> Application {
    with_cache("database")
}
fn with_cache(store: &str) -> Application {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", store),
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("INERTIA_SSR", "false"),
            ("SESSION_DRIVER", "memory"),
        ])
        .refresh_database()
        .seed_once(seeder::database)
        .create()
}

async fn titles(genre: &str, text: &str, sort: Sort) -> Vec<String> {
    let movies = data::search(genre, text, sort).await.unwrap();
    movies.into_iter().map(|movie| movie.title).collect()
}

#[laravel::test(app = app)]
async fn movies_are_found_by_title_genre_and_review(_app: Application) {
    assert_eq!(titles("", "", Sort::Title).await.len(), 12);
    assert_eq!(titles("", "MATRIX", Sort::Title).await, ["The Matrix"]);
    assert_eq!(
        titles("Crime", "", Sort::Title).await,
        ["Heat", "Knives Out"]
    );
    assert_eq!(
        titles("", "bathhouse", Sort::Title).await,
        ["Spirited Away"]
    );
    assert_eq!(titles("Crime", "bathhouse", Sort::Title).await, [""; 0]);
    assert_eq!(titles("", "100%", Sort::Title).await, [""; 0]);
}

#[laravel::test(app = app)]
async fn movies_are_sorted_by_rating_and_reviews(_app: Application) {
    let rated = titles("", "", Sort::Rating).await;
    assert_eq!(
        rated[..4],
        ["Spirited Away", "Arrival", "Knives Out", "Alien"]
    );
    assert_eq!(titles("", "", Sort::Reviews).await[0], "Spirited Away");
}

#[laravel::test(app = app)]
async fn a_visitor_has_one_rating_and_can_take_it_back(_app: Application) {
    let heat = seeder::id("Heat").await.unwrap();
    let numbers = async || {
        let movie = data::movie(heat).await.unwrap();
        (movie.likes, movie.loves)
    };
    assert_eq!(numbers().await, (0, 0));
    data::rate("me", heat, Some(Score::Like)).await.unwrap();
    assert_eq!(numbers().await, (1, 0));
    data::rate("me", heat, Some(Score::LikeVeryMuch))
        .await
        .unwrap();
    assert_eq!(numbers().await, (0, 1));
    assert_eq!(
        data::score_of("me".into(), heat).await.unwrap(),
        Some(Score::LikeVeryMuch)
    );
    data::rate("me", heat, None).await.unwrap();
    assert_eq!(numbers().await, (0, 0));
    assert_eq!(data::score_of("me".into(), heat).await.unwrap(), None);
}

#[laravel::test(app = app)]
async fn lists_are_cached_until_a_visitor_changes_something(_app: Application) {
    lists_are_cached().await;
}

#[laravel::test(app = app_with_database_cache)]
async fn lists_are_cached_in_the_database(_app: Application) {
    lists_are_cached().await;
}

async fn lists_are_cached() {
    let heat = seeder::id("Heat").await.unwrap();
    let likes = async || data::search("Crime", "", Sort::Title).await.unwrap()[0].likes;
    assert_eq!(likes().await, 0);
    db::query!(
        "INSERT INTO ratings (movie_id, visitor, score) VALUES ({heat}, 'behind the back', 'like')"
    )
    .insert()
    .await
    .unwrap();
    assert_eq!(likes().await, 0);
    data::rate("me", heat, Some(Score::Like)).await.unwrap();
    assert_eq!(likes().await, 2);
}

#[laravel::test(app = app)]
async fn what_does_not_exist_is_not_found(app: Application) {
    app.get("/movies/999999").await.assert_not_found();
    app.get("/?genre=Unknown").await.assert_not_found();
    // Laravel's `Query` takes the default, where axum's answers 400.
    app.get("/?sort=worst&q=").await.assert_ok();
    assert!(data::rate("me", 999_999, Some(Score::Like)).await.is_err());
    app.get("/?genre=Crime")
        .await
        .assert_ok()
        .assert_see("Knives Out");
}

#[test]
fn the_typescript_interface_is_up_to_date() {
    inertia_rsc::check_typescript!();
}

#[laravel::test(app = app)]
async fn links_lead_to_a_page(app: Application) {
    inertia_rsc::check_links!(app);
}

/// The markup itself, without a request or a browser.
#[laravel::test(app = app)]
async fn a_movie_shows_its_reviews(_app: Application) {
    let found = data::search("", "Heat", Sort::Title)
        .await
        .unwrap()
        .remove(0);
    data::review(found.id, "Ada", "Loud and long")
        .await
        .unwrap();
    let page = inertia_rsc::testing::show(crate::pages::movie(&found, None))
        .await
        .unwrap();

    assert_eq!(page.find("title").text(), format!("Heat ({})", found.year));
    page.find(".reviews").assert_see("Loud and long Ada,");
    page.at_first()
        .assert_see("Looking for similar movies…")
        .assert_dont_see("Knives Out");
    assert_eq!(page.find_all("RateButton")[1].prop("chosen"), false);
    // The client component gets a promise, and this is its value.
    assert_eq!(
        page.find("Similar").prop("movies")[0]["title"],
        "Knives Out"
    );
}

#[laravel::test(app = app)]
async fn a_visitor_rates_a_movie(app: Application) {
    let heat = seeder::id("Heat").await.unwrap();
    let page = format!("/movies/{heat}");
    let rate = |score| testing::action(&app, &page, actions::rate.bind(heat).bind(score));
    let first = rate(Some(Score::Like)).await;
    assert!(testing::answer(&first).result.is_null());
    assert_eq!(testing::answer(&first).redirect, None);
    assert_eq!(data::movie(heat).await.unwrap().likes, 1);
    // The same visitor, who takes it back.
    let again = rate(None).with_cookies_from(&first).await;
    again.assert_ok();
    assert_eq!(data::movie(heat).await.unwrap().likes, 0);
}

#[laravel::test(app = app)]
async fn a_review_needs_a_name_and_a_text(app: Application) {
    let heat = seeder::id("Heat").await.unwrap();
    let page = format!("/movies/{heat}?from=\"a b\"")
        .replace('"', "%22")
        .replace(' ', "%20");
    let review = |fields: [(&str, &str); 2]| {
        let before = ReviewState { errors: None };
        let fields = fields.map(|(name, value)| (name.to_owned(), value.to_owned()));
        testing::submit(
            &app,
            &page,
            actions::add_review.bind(heat).bind(before),
            fields,
        )
    };
    let wrong = testing::answer(&review([("name", ""), ("body", "Loud")]).await).result;
    assert!(wrong["errors"]["name"][0].is_string(), "{wrong}");
    assert!(wrong["errors"]["body"].is_null(), "{wrong}");
    let odd = "--rsc\r\nÉén \"regel\"\r\n";
    let good = testing::answer(&review([("name", "Ada"), ("body", odd)]).await).result;
    assert!(good["errors"].is_null(), "{good}");
    assert!(app.get(&page).await.text().contains("regel"));
}

#[laravel::test(app = app)]
#[should_panic(expected = "404")]
async fn an_answer_of_an_action_that_failed(app: Application) {
    let missing = actions::rate.bind(999_999).bind(Some(Score::Like));
    let _ = testing::answer(&testing::action(&app, "/", missing).await);
}

#[laravel::test(app = app)]
async fn a_question_is_answered_from_the_movies_and_asked_once(app: Application) {
    let model = Guide::fake()
        .reply("Heat, of course.")
        .prevent_stray_prompts();
    app.get("/ask").await.assert_ok();
    model.assert_not_prompted();

    for _ in 0..2 {
        let answer = testing::show(pages::ask("What should I see?".into())).await;
        answer.unwrap().assert_see("Heat, of course.");
    }
    model.assert_prompted_times(1);
    model.assert_prompted(|prompt| prompt.text() == "What should I see?");
}

#[laravel::test(app = app)]
async fn one_visitor_cannot_use_up_the_questions_of_all(app: Application) {
    for _ in 0..crate::QUESTIONS {
        app.get("/ask").with_ip([203, 0, 113, 7]).await;
    }
    let again = app.get("/ask").with_ip([203, 0, 113, 7]).await;
    again.assert_too_many_requests();
    app.get("/ask").with_ip([203, 0, 113, 8]).await.assert_ok();
}

#[laravel::test(app = app)]
async fn a_question_is_not_longer_than_it_may_be(app: Application) {
    let model = Guide::fake().reply("Heat.").prevent_stray_prompts();
    let long = "é".repeat(LONGEST + 1);
    app.get(format!("/ask?question=%20{long}"))
        .await
        .assert_ok();
    model.assert_prompted(|prompt| prompt.text() == "é".repeat(LONGEST));
}
