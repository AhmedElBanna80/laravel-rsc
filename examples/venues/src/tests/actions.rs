//! Calling a Rust function from the browser.
use inertia_rsc::rust_rsc::{el, props as rsc_props, suspense, Props};
use inertia_rsc::{action, ActionContext, FormData, Rsc};
use laravel::auth::{Authenticated, UserProvider};
use laravel::hash::PasswordHash;
use laravel::inertia::{self, props, Page};
use laravel::session::Session;
use laravel::testing::prelude::*;
use laravel::testing::TestResponse;
use laravel::validation::Validate;
use serde::Deserialize;
use serde_json::{json, Value};

use super::{debug_app, production_app};

pub fn routes(route: &mut Router) {
    route.get("/with-actions", with_actions);
}

#[derive(Clone)]
pub struct User {
    name: &'static str,
}
impl laravel::auth::Authenticatable for User {
    type Id = u64;
    fn auth_id(&self) -> u64 {
        1
    }
    fn auth_password(&self) -> Option<&PasswordHash> {
        None
    }
    fn remember_token(&self) -> Option<&str> {
        None
    }
}

#[action]
async fn who_am_i(cx: ActionContext) -> laravel::Result<String> {
    let user = cx.extract::<Authenticated<User>>().await?;
    Ok(user.name.to_owned())
}

/// Something that is remembered from one call to the next.
#[action]
async fn count(cx: ActionContext, _label: Option<String>) -> laravel::Result<u32> {
    let session = cx.extract::<Session>().await?;
    let calls = session.get::<u32>("calls").unwrap_or(0) + 1;
    session.put("calls", calls);
    Ok(calls)
}

#[action]
async fn panics(_: ActionContext) -> laravel::Result<()> {
    panic!("a secret detail")
}

#[action]
async fn optional(_: ActionContext, first: u32, second: Option<u32>) -> laravel::Result<Value> {
    Ok(json!([first, second]))
}

#[action]
async fn boxes(_: ActionContext, form: FormData) -> laravel::Result<Vec<String>> {
    Ok(form.get_all("box").map(str::to_owned).collect())
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct Strict {
    #[validate(required)]
    text: String,
}

/// Passes a validation error on, instead of returning the messages.
#[action]
async fn strict(cx: ActionContext, form: FormData) -> laravel::Result<String> {
    Ok(form.validate::<Strict>(&cx).await?.text)
}

#[action]
async fn large(_: ActionContext, by: u64) -> laravel::Result<Vec<u64>> {
    Ok(vec![(1 << 53) - 1 + by])
}

async fn with_actions(rsc: Rsc) -> laravel::Result<Page> {
    let button = |value: &str| {
        el(
            "form",
            Props::new().with("action", count.bind(Some(value.to_owned()))),
            (),
        )
    };
    let slow = button("$slow");
    let node = el(
        "main",
        (),
        (
            button("$x \"q\" </script>"),
            el("p", rsc_props! { title: "rsc-action" }, "rsc-action"),
            suspense("wait", async {
                tokio::task::yield_now().await;
                slow
            }),
        ),
    );
    let content = rsc.render(node).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

/// The content type keeps Laravel from reading the body as the request's input.
const CALL: &str = "application/x-rsc-action";

async fn call(app: &Application, id: &str, args: Value) -> TestResponse {
    let name = |module: &str| format!("venues::{module}::{id}");
    let id = match id {
        "who_am_i" | "count" | "panics" | "optional" | "boxes" | "strict" | "large" => {
            name("tests::actions")
        }
        _ => name("actions"),
    };
    app.post("/_rsc/action")
        .header("Sec-Fetch-Site", "same-origin")
        .header("Accept", "application/json")
        .header("Content-Type", CALL)
        .body(json!({ "id": id, "args": args }).to_string())
        .await
}

/// The rows of a finished piece of content, by id.
fn rows(flight: &str) -> Vec<(&str, &str)> {
    flight
        .lines()
        .map(|row| row.split_once(':').unwrap())
        .collect()
}

#[laravel::test(app = debug_app)]
async fn an_action_is_written_as_a_server_function(app: Application) {
    let response = app
        .get("/with-actions")
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", super::streaming::version())
        .header("X-Inertia-Partial-Component", "Venues")
        .header("X-Inertia-Partial-Data", "content")
        .await;
    let flight = response.json()["props"]["content"]["flight"]
        .as_str()
        .unwrap()
        .to_owned();
    let rows = rows(&flight);
    let functions: Vec<_> = rows
        .iter()
        .filter(|(_, row)| row.contains("::count"))
        .collect();
    assert_eq!(functions.len(), 2, "{flight}");
    assert_ne!(functions[0].0, functions[1].0);
    for (id, _) in &functions {
        assert!(
            flight.contains(&format!("\"action\":\"$h{id}\"")),
            "{flight}"
        );
    }
    // `$` starts a reference in React's format, so text that has one is escaped.
    let row: Value = serde_json::from_str(functions[0].1).unwrap();
    assert_eq!(row["id"], "venues::tests::actions::count");
    assert_eq!(row["bound"], json!(["$$x \"q\" </script>"]));
    // The function comes before what refers to it.
    assert!(flight.find("::count").unwrap() < flight.find("\"action\"").unwrap());
}

#[laravel::test(app = debug_app)]
async fn calls_from_elsewhere_are_refused(app: Application) {
    let body = json!({ "id": "venues::actions::like", "args": [1] });
    let forged = app
        .post("/_rsc/action")
        .header("Sec-Fetch-Site", "cross-site")
        .header("Content-Type", CALL)
        .body(body.to_string());
    forged.await.assert_forbidden();
    // What a form on another site could send, where no other check applies.
    let json = app.post("/_rsc/action").json(&body);
    json.await.assert_status(415);
}

#[laravel::test(app = debug_app)]
async fn only_registered_functions_can_be_called(app: Application) {
    call(&app, "notes", json!([])).await.assert_not_found();
}

#[laravel::test(app = debug_app)]
async fn arguments_are_checked(app: Application) {
    call(&app, "remove_note", json!(["x"]))
        .await
        .assert_status(422);
    call(&app, "remove_note", json!([]))
        .await
        .assert_status(422);
    call(&app, "remove_note", json!("x"))
        .await
        .assert_client_error();
    // As in JavaScript: an extra argument is ignored, a missing one is nothing.
    let response = call(&app, "optional", json!([1])).await;
    response
        .assert_ok()
        .assert_exact_json(json!({ "result": [1, null] }));
    let response = call(&app, "optional", json!([1, 2, { "$form": [] }])).await;
    response
        .assert_ok()
        .assert_exact_json(json!({ "result": [1, 2] }));
}

#[laravel::test(app = debug_app)]
async fn a_form_is_validated_with_laravels_rules(app: Application) {
    let save = async |text: &str| {
        let form = json!({ "$form": [["text", text]] });
        call(&app, "add_note", json!([{ "errors": null }, form])).await
    };
    let response = save("").await;
    response
        .assert_ok()
        .assert_json_path("result.errors.text.0", "The text field is required.");
    let response = save("Thank you & <b>goodbye</b> +1").await;
    response
        .assert_ok()
        .assert_exact_json(json!({ "result": { "errors": null } }));
    let notes = crate::actions::notes();
    assert_eq!(notes.last().unwrap().text, "Thank you & <b>goodbye</b> +1");
}

#[laravel::test(app = debug_app)]
async fn an_action_can_redirect(app: Application) {
    let response = call(&app, "leave", json!([])).await;
    response
        .assert_ok()
        .assert_exact_json(json!({ "redirect": "/" }));
}

#[laravel::test(app = debug_app)]
async fn an_action_knows_the_signed_in_user(app: Application) {
    call(&app, "who_am_i", json!([]))
        .await
        .assert_unauthorized();
    let response = app
        .post("/_rsc/action")
        .acting_as(&User { name: "Sam" })
        .header("Sec-Fetch-Site", "same-origin")
        .header("Accept", "application/json")
        .header("Content-Type", CALL)
        .body(json!({ "id": "venues::tests::actions::who_am_i", "args": [] }).to_string())
        .await;
    response
        .assert_ok()
        .assert_exact_json(json!({ "result": "Sam" }));
}

#[laravel::test(app = debug_app)]
async fn an_action_can_use_the_session(app: Application) {
    let first = call(&app, "count", json!([])).await;
    first.assert_exact_json(json!({ "result": 1 }));
    first.assert_session_has("calls", 1);
}

#[laravel::test(app = production_app)]
async fn a_failure_shows_no_details_in_production(app: Application) {
    for id in ["fail", "panics"] {
        let response = call(&app, id, json!([])).await;
        response
            .assert_internal_server_error()
            .assert_dont_see("the pen has run dry")
            .assert_dont_see("secret");
    }
}

#[laravel::test(app = debug_app)]
async fn a_failure_shows_details_in_development(app: Application) {
    let response = call(&app, "fail", json!([])).await;
    response
        .assert_internal_server_error()
        .assert_see("the pen has run dry");
}

/// Finds the only user there is.
pub struct Users;
impl UserProvider for Users {
    type User = User;
    async fn find(&self, _: &u64) -> laravel::Result<Option<User>> {
        Ok(None)
    }
    async fn find_for_login(&self, _: &str) -> laravel::Result<Option<User>> {
        Ok(None)
    }
    async fn update_password(&self, _: &User, _: &PasswordHash) -> laravel::Result<()> {
        Ok(())
    }
    async fn update_remember_token(&self, _: &User, _: &str) -> laravel::Result<()> {
        Ok(())
    }
}

/// Without a `Sec-Fetch-Site` that vouches for the request, Laravel looks for a token, and
/// reads the request's input to find one.
#[laravel::test(app = debug_app)]
async fn a_form_is_validated_when_only_a_token_is_sent(app: Application) {
    let page = app.get("/guest-book").await;
    let token = page.cookie("XSRF-TOKEN").unwrap();
    let form = json!({ "$form": [["text", "By token"]] });
    let body = json!({ "id": "venues::actions::add_note", "args": [{ "errors": null }, form], "text": "" });
    let request = |token: &str| {
        app.post("/_rsc/action")
            .with_cookies_from(&page)
            .header("Sec-Fetch-Site", "cross-site")
            .header("Accept", "application/json")
            .header("Content-Type", CALL)
            .header("X-CSRF-TOKEN", token)
            .body(body.to_string())
    };
    request("wrong").await.assert_forbidden();
    let response = request(&token).await;
    response
        .assert_ok()
        .assert_exact_json(json!({ "result": { "errors": null } }));
}

#[laravel::test(app = debug_app)]
async fn a_form_field_can_have_several_values(app: Application) {
    let form = json!({ "$form": [["box", "a"], ["other", "x"], ["box", "b"]] });
    let response = call(&app, "boxes", json!([form])).await;
    response
        .assert_ok()
        .assert_exact_json(json!({ "result": ["a", "b"] }));
}

#[laravel::test(app = debug_app)]
async fn a_validation_error_that_is_passed_on_has_the_messages(app: Application) {
    let response = call(&app, "strict", json!([{ "$form": [["text", ""]] }])).await;
    response
        .assert_status(422)
        .assert_json_path("errors.text.0", "The text field is required.");
}

/// JavaScript would turn it into another number, perhaps another record's id.
#[laravel::test(app = debug_app)]
async fn a_number_that_a_browser_would_round_is_an_error(app: Application) {
    call(&app, "large", json!([0])).await.assert_ok();
    call(&app, "large", json!([1])).await.assert_status(500);
    assert!(std::panic::catch_unwind(|| large.bind(1 << 53)).is_err());
}

/// The TypeScript interface of the actions, as committed. While you develop,
/// the running app keeps it up to date.
#[test]
fn the_typescript_interface_is_up_to_date() {
    inertia_rsc::check_typescript!();
}
