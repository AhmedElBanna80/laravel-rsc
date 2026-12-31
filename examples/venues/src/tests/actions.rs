//! Calling a Rust function from the browser.
use inertia_rsc::rust_rsc::{el, suspense, Props};
use inertia_rsc::{action, testing, ActionContext, FieldErrors, FormData, Rsc};
use laravel::auth::{Authenticated, UserProvider};
use laravel::hash::PasswordHash;
use laravel::http::{Request, Response, UploadedFile};
use laravel::inertia::{self, props, Page};
use laravel::rate_limit::Limit;
use laravel::session::Session;
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use laravel::validation::Validate;
use serde::Deserialize;
use serde_json::{json, Value};

use super::{debug_app, production_app};

pub fn routes(route: &mut Router) {
    route.get("/with-actions", with_actions);
    route.get("/calls", calls_page);
    route.get("/members", members_page);
    route.get("/shelf", shelf_page);
}

static BOOKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[inertia_rsc::once_per_request]
async fn books() -> u32 {
    BOOKS.load(std::sync::atomic::Ordering::SeqCst)
}

/// Reads before it changes something, and does not update a tag.
#[action]
async fn add_book(_: ActionContext) -> laravel::Result<u32> {
    let before = books().await;
    BOOKS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    Ok(before)
}

async fn shelf_page(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc
        .render(suspense("wait", async {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            el("p", (), format!("{} books, slowly", books().await))
        }))
        .await?;
    Ok(inertia::render(
        "Venues",
        props! { books => books().await, content => content },
    ))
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
async fn strict(_: ActionContext, form: FormData) -> laravel::Result<String> {
    Ok(form.validate::<Strict>().await?.text)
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
            el("p", Props::new().with("title", "rsc-action"), "rsc-action"),
            suspense("wait", async {
                tokio::task::yield_now().await;
                slow
            }),
        ),
    );
    let content = rsc.render(node).await?;
    Ok(inertia::render("Venues", props! { content => content }))
}

/// What an action did is on the page that comes back with its answer.
async fn calls_page(session: Session, rsc: Rsc, request: Request) -> laravel::Result<Page> {
    let calls = session.get::<u32>("calls").unwrap_or(0);
    let content = rsc
        .render(suspense("wait", async move {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            el("p", (), format!("{calls} calls, slowly"))
        }))
        .await?;
    let seen = format!("{} {}", request.method(), request.full_url());
    Ok(inertia::render(
        "Venues",
        props! { calls => calls, seen => seen, content => content },
    ))
}

/// Sends guests away.
async fn members_page(user: Option<Authenticated<User>>) -> laravel::Result<Response> {
    if user.is_none() {
        return Ok(Redirect::to("/login").into_response());
    }
    Ok(inertia::render("Venues", props! {}).into_response())
}

/// Tells the browser that the page has not changed.
#[action]
async fn quiet(cx: ActionContext) -> laravel::Result<u32> {
    cx.skip_refresh();
    Ok(7)
}

/// Twice a minute for each visitor.
#[action]
async fn seldom(cx: ActionContext) -> laravel::Result<u32> {
    cx.limit(Limit::per_minute(2)).await?;
    cx.skip_refresh();
    Ok(8)
}

/// Once a minute, with a message for the form.
#[action]
async fn once(
    cx: ActionContext,
    _: Option<FieldErrors>,
    _: FormData,
) -> laravel::Result<Option<FieldErrors>> {
    let limited = cx.limit(Limit::per_minute(1)).await;
    Ok(FieldErrors::catch(limited)?.err())
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct Album {
    #[validate(required)]
    title: String,
    #[validate(required, max_kilobytes(100))]
    photo: UploadedFile,
}

#[action]
async fn upload(_: ActionContext, by: String, form: FormData) -> laravel::Result<String> {
    let album = form.validate::<Album>().await?;
    let photo = album.photo.bytes().await?;
    let (name, size) = (album.photo.client_name(), photo.len());
    Ok(format!("{} by {by}: {name}, {size} bytes", album.title))
}

/// The content type keeps Laravel from reading the body as the request's input.
const CALL: &str = "application/x-rsc-action";

/// Where an action is called: a page, with the action in the query.
fn address(page: &str, action: &str) -> String {
    let own = "who_am_i count panics optional boxes strict large quiet seldom upload add_book";
    let module = if own.split(' ').any(|name| name == action) {
        "venues::tests::actions"
    } else {
        "venues::actions"
    };
    let and = if page.contains('?') { '&' } else { '?' };
    format!("{page}{and}_rsc_action={module}::{action}")
}

/// A call by the script, on the page `/calls`.
fn request(app: &Application, action: &str, args: Value) -> TestRequest {
    from_script(app.post(address("/calls", action)))
        .header("Content-Type", CALL)
        .body(args.to_string())
}

fn from_script(request: TestRequest) -> TestRequest {
    request
        .header("X-Rsc-Action", "1")
        .header("X-Inertia-Version", super::streaming::version())
        .header("Sec-Fetch-Site", "same-origin")
        .header("Accept", "application/json")
}

/// A form with the fields as a browser writes them. `name;filename` is a file.
fn multipart(request: TestRequest, fields: &[(&str, &str)]) -> TestRequest {
    let mut body = String::new();
    for (name, value) in fields {
        let name = name.replace(';', "\"; filename=\"");
        body +=
            &format!("--b\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n");
    }
    request
        .header("Content-Type", "multipart/form-data; boundary=b")
        .body(body + "--b--\r\n")
}

/// The answer to a call: the result, the page, and the rows of its slow parts.
struct Answer {
    head: Value,
    page: Value,
    rows: Vec<Value>,
}

fn answer(response: &TestResponse) -> Answer {
    response.assert_ok().assert_header("X-Rsc-Action", "1");
    let text = response.text();
    let mut lines = text.lines().map(|line| serde_json::from_str(line).unwrap());
    let head: Value = lines.next().unwrap();
    let page = if head["page"] == true {
        lines.next().unwrap()
    } else {
        Value::Null
    };
    Answer {
        head,
        page,
        rows: lines.collect(),
    }
}

/// What the function returned.
async fn result(app: &Application, action: &str, args: Value) -> Value {
    answer(&request(app, action, args).await).head["result"].clone()
}

async fn call(app: &Application, action: &str, args: Value) -> TestResponse {
    request(app, action, args).await
}

/// What an action has read is not what the page shows after it.
#[laravel::test(app = debug_app)]
async fn the_page_after_an_action_reads_again(app: Application) {
    let response = from_script(app.post(address("/shelf", "add_book")))
        .header("Content-Type", CALL)
        .body("[]")
        .await;
    let Answer { head, page, rows } = answer(&response);
    assert_eq!(head["result"], 0);
    assert_eq!(page["props"]["books"], 1);
    assert!(format!("{rows:?}").contains("1 books, slowly"), "{rows:?}");
}

#[laravel::test(app = debug_app)]
async fn the_answer_has_the_result_the_page_and_its_slow_parts(app: Application) {
    let response = from_script(app.post(address("/calls?q=a%20b", "count")))
        .header("Content-Type", CALL)
        .body("[]")
        .await;
    let Answer { head, page, rows } = answer(&response);
    assert_eq!(head["result"], 1);
    // The page is made after the action, in the same request and session.
    assert_eq!(page["component"], "Venues");
    assert_eq!(page["props"]["calls"], 1);
    assert_eq!(page["url"], "/calls?q=a%20b");
    let seen = page["props"]["seen"].as_str().unwrap();
    assert!(
        seen.starts_with("GET ") && seen.ends_with("/calls?q=a%20b"),
        "{seen}"
    );
    // The browser recognizes the slow parts by the id of the content.
    let content = &page["props"]["content"];
    assert_eq!(content["open"], 1);
    assert_eq!(content["url"], "/calls?q=a%20b");
    assert_eq!(head["content"], content["id"]);
    assert!(rows[0].to_string().contains("1 calls, slowly"), "{rows:?}");
    assert_eq!(rows.last().unwrap(), &json!(["content", null]));
    response.assert_session_has("calls", 1);
}

#[laravel::test(app = debug_app)]
async fn an_action_can_leave_the_page_as_it_is(app: Application) {
    let response = call(&app, "quiet", json!([])).await;
    assert_eq!(response.text().trim(), r#"{"result":7}"#);
}

/// The action may have signed the visitor out. The browser then asks for the page itself.
#[laravel::test(app = debug_app)]
async fn a_page_that_sends_the_visitor_away_is_left_out(app: Application) {
    let request = from_script(app.post(address("/members", "count")));
    let response = request.header("Content-Type", CALL).body("[]").await;
    let Answer { head, .. } = answer(&response);
    assert_eq!(head, json!({ "result": 1, "page": false }));
}

#[laravel::test(app = debug_app)]
async fn files_arrive_with_the_other_fields_of_the_form(app: Application) {
    let fields = |title| {
        [
            ("title", title),
            ("photo;garden.png", "pixels"),
            ("$args", r#"["Sam",{"$form":0}]"#),
        ]
    };
    let send = |title| {
        multipart(
            from_script(app.post(address("/calls", "upload"))),
            &fields(title),
        )
    };
    let answer = answer(&send("Garden").await);
    assert_eq!(answer.head["result"], "Garden by Sam: garden.png, 6 bytes");
    send("")
        .await
        .assert_status(422)
        .assert_json_path("errors.title.0", "The title field is required.");
}

/// A form that is sent before the scripts run, or without any.
fn from_browser(app: &Application, address: &str, fields: &[(&str, &str)]) -> TestRequest {
    multipart(app.post(address), fields).header("Sec-Fetch-Site", "same-origin")
}

#[laravel::test(app = debug_app)]
async fn a_form_works_without_a_script(app: Application) {
    let to = address("/calls", "count") + "&_rsc_args=3";
    let response = from_browser(&app, &to, &[("$args:3", r#"["label"]"#), ("$args:4", "no")]).await;
    response
        .assert_status(303)
        .assert_header("Location", "/calls")
        .assert_session_has("calls", 1);
    // The address in the form has no room for the page's own query.
    let request = from_browser(&app, &address("/calls", "quiet"), &[]);
    let response = request
        .header("Referer", "http://localhost:8000/calls?q=1")
        .await;
    response.assert_header("Location", "/calls?q=1");
    let request = from_browser(&app, &address("/calls", "quiet"), &[]);
    let response = request
        .header("Referer", "https://elsewhere.test/other?q=1")
        .await;
    response.assert_header("Location", "/calls");
    let response = from_browser(&app, &address("/calls", "leave"), &[]).await;
    response.assert_status(303).assert_header("Location", "/");
}

#[laravel::test(app = debug_app)]
async fn a_form_without_a_script_has_its_fields_and_files(app: Application) {
    let to = address("/calls", "upload") + "&_rsc_args=1";
    let fields = [
        ("$args:1", r#"["Sam"]"#),
        ("title", ""),
        ("photo;a.png", "x"),
    ];
    let response = from_browser(&app, &to, &fields)
        .header("Referer", "http://localhost:8000/calls")
        .await;
    // Laravel's own way: back to the form, with the messages in the session.
    response
        .assert_redirect_to("/calls")
        .assert_invalid(&["title"]);
    let response = from_browser(&app, &address("/calls", "fail"), &[]).await;
    response.assert_internal_server_error();
}

/// The messages that an action returns are nowhere to be seen without a script, so
/// they go back to the page in Laravel's own way.
#[laravel::test(app = debug_app)]
async fn messages_are_not_lost_without_a_script(app: Application) {
    let to = address("/guest-book", "add_note") + "&_rsc_args=1";
    let fields = [("$args:1", r#"[{"errors":null}]"#), ("text", " ")];
    let response = from_browser(&app, &to, &fields)
        .header("Referer", "http://localhost:8000/guest-book")
        .await;
    response
        .assert_redirect_to("/guest-book")
        .assert_invalid(&["text"]);
}

#[laravel::test(app = debug_app)]
async fn an_action_can_be_limited_for_each_visitor(app: Application) {
    let call = |ip: &'static str, page: &'static str| {
        from_script(app.post(address(page, "seldom")))
            .header("Content-Type", CALL)
            .with_ip(ip.parse::<std::net::IpAddr>().unwrap())
            .body("[]")
    };
    call("203.0.113.5", "/calls").await.assert_ok();
    call("203.0.113.5", "/calls").await.assert_ok();
    // The caller chooses the page, which makes no difference.
    call("203.0.113.5", "/guest-book").await.assert_status(429);
    call("203.0.113.6", "/calls").await.assert_ok();
    request(&app, "quiet", json!([])).await.assert_ok();
    // A user is the same one everywhere.
    let sam = User { name: "Sam" };
    for (ip, status) in [
        ("203.0.113.5", 200),
        ("203.0.113.6", 200),
        ("203.0.113.7", 429),
    ] {
        let response = call(ip, "/calls").acting_as(&sam).await;
        response.assert_status(status);
    }
}

#[laravel::test(app = debug_app)]
async fn a_limit_can_be_a_message_in_the_form(app: Application) {
    let send = || testing::submit(&app, "/calls", once.bind(None), [("text", "a")]);
    assert_eq!(testing::answer(&send().await).result, json!(null));
    let errors = testing::answer(&send().await).result;
    let message = errors["limit"][0].as_str().unwrap();
    assert!(
        message.starts_with("Too many attempts. Try again in "),
        "{message}"
    );
}

/// `web` middleware from before `install!` guards actions too. It sees a `GET`.
#[laravel::test(app = debug_app)]
async fn middleware_of_the_app_runs_before_the_action(app: Application) {
    let send = |header: &'static str| request(&app, "count", json!([])).header(header, "1");
    send("X-Read-Only")
        .await
        .assert_status(503)
        .assert_session_missing("calls");
    send("X-Other").await.assert_ok();
    app.get("/calls")
        .header("X-Read-Only", "1")
        .await
        .assert_ok();
}

#[laravel::test(app = debug_app)]
async fn a_form_is_held_to_laravels_limits(app: Application) {
    let photo = "x".repeat(17 << 20);
    let fields = [
        ("title", "Large"),
        ("photo;a.png", &photo),
        ("$args", r#"["Sam",{"$form":0}]"#),
    ];
    let to = address("/calls", "upload");
    multipart(from_script(app.post(to)), &fields)
        .await
        .assert_status(413);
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
    // The bound arguments are in the id: then nothing in it is a reference.
    let row: Value = serde_json::from_str(functions[0].1).unwrap();
    let id = r#"venues::tests::actions::count ["$x \"q\" </script>"]"#;
    assert_eq!(row, json!({ "id": id, "bound": null }));
    // The function comes before what refers to it.
    assert!(flight.find("::count").unwrap() < flight.find("\"action\"").unwrap());
}

#[laravel::test(app = debug_app)]
async fn calls_from_elsewhere_are_refused(app: Application) {
    let before = crate::actions::notes().len();
    for site in ["cross-site", "same-site", "none"] {
        let to = address("/calls", "remove_note") + "&_rsc_args=1";
        let form = multipart(app.post(&to), &[("$args:1", "[1]")]);
        form.header("Sec-Fetch-Site", site).await.assert_forbidden();
        let script = app
            .post(&to)
            .header("X-Rsc-Action", "1")
            .header("Sec-Fetch-Site", site);
        script
            .header("Content-Type", CALL)
            .body("[1]")
            .await
            .assert_forbidden();
    }
    assert_eq!(crate::actions::notes().len(), before);
    // Opening an address never calls anything.
    app.get(address("/calls", "count"))
        .await
        .assert_ok()
        .assert_session_missing("calls");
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
    assert_eq!(result(&app, "optional", json!([1])).await, json!([1, null]));
    assert_eq!(
        result(&app, "optional", json!([1, 2, { "x": [] }])).await,
        json!([1, 2])
    );
    // A form that was announced but not sent.
    call(&app, "boxes", json!([{ "$form": 0 }]))
        .await
        .assert_status(422);
}

#[laravel::test(app = debug_app)]
async fn a_form_is_validated_with_laravels_rules(app: Application) {
    let save = async |text: &str| {
        let fields = [
            ("text", text),
            ("$args", r#"[{"errors":null},{"$form":0}]"#),
        ];
        answer(
            &multipart(
                from_script(app.post(address("/calls", "add_note"))),
                &fields,
            )
            .await,
        )
        .head
    };
    assert_eq!(
        save("").await["result"]["errors"]["text"][0],
        "The text field is required."
    );
    assert_eq!(
        save("Thank you & <b>goodbye</b> +1").await["result"]["errors"],
        Value::Null
    );
    let notes = crate::actions::notes();
    assert_eq!(notes.last().unwrap().text, "Thank you & <b>goodbye</b> +1");
}

#[laravel::test(app = debug_app)]
async fn an_action_can_redirect(app: Application) {
    let Answer { head, .. } = answer(&call(&app, "leave", json!([])).await);
    assert_eq!(head, json!({ "redirect": "/" }));
}

#[laravel::test(app = debug_app)]
async fn a_redirect_says_which_argument_is_the_state_of_the_form(app: Application) {
    let args = json!([{ "said": null }, { "$form": 0 }]);
    let args = args.to_string();
    let call = from_script(app.post(address("/calls", "next_step")));
    let Answer { head, .. } = answer(&multipart(call, &[("$args", args.as_str())]).await);
    assert_eq!(head, json!({ "redirect": "/steps?at=2", "state": 0 }));
}

#[laravel::test(app = debug_app)]
async fn an_action_knows_the_signed_in_user(app: Application) {
    call(&app, "who_am_i", json!([]))
        .await
        .assert_unauthorized();
    let sam = User { name: "Sam" };
    let response = request(&app, "who_am_i", json!([])).acting_as(&sam).await;
    assert_eq!(answer(&response).head["result"], "Sam");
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

/// Without a `Sec-Fetch-Site` that vouches for the request, Laravel looks for a token.
#[laravel::test(app = debug_app)]
async fn a_token_vouches_for_a_call_too(app: Application) {
    let page = app.get("/guest-book").await;
    let token = page.cookie("XSRF-TOKEN").unwrap();
    let send = |token: &str| {
        let request = app
            .post(address("/calls", "boxes"))
            .with_cookies_from(&page);
        multipart(request, &[("box", "a"), ("$args", r#"[{"$form":0}]"#)])
            .header("X-Rsc-Action", "1")
            .header("Sec-Fetch-Site", "none")
            .header("X-CSRF-TOKEN", token)
    };
    send("wrong").await.assert_forbidden();
    assert_eq!(answer(&send(&token).await).head["result"], json!(["a"]));
}

#[laravel::test(app = debug_app)]
async fn a_form_field_can_have_several_values(app: Application) {
    let fields = [
        ("box", "a"),
        ("other", "x"),
        ("box", "b"),
        ("$args", r#"[{"$form":0}]"#),
    ];
    let response = multipart(from_script(app.post(address("/calls", "boxes"))), &fields).await;
    assert_eq!(answer(&response).head["result"], json!(["a", "b"]));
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
