//! Arguments of actions that a visitor can neither read nor change.
use inertia_rsc::rust_rsc::{el, lazy, render_to_string, suspense, Props};
use inertia_rsc::{
    action, on_request_error, ActionContext, CheckCalls, FindCalls, PreventRequestForgery, Rsc,
    RscMiddleware, Sealed, StoredPages,
};
use laravel::testing::prelude::*;
use std::sync::Mutex;

#[action]
async fn remove(
    _cx: ActionContext,
    Sealed(id): Sealed<u32>,
    Sealed(owner): Sealed<u32>,
) -> laravel::Result<u32> {
    Ok(id * 100 + owner)
}
#[action]
async fn show(
    _cx: ActionContext,
    Sealed(id): Sealed<u32>,
    Sealed(_): Sealed<u32>,
) -> laravel::Result<u32> {
    Ok(id)
}

async fn page() -> &'static str {
    "page"
}

async fn slow(rsc: Rsc) -> laravel::Result<String> {
    let photos = lazy(async { Err::<&str, _>(laravel::Error::msg("no photos")) });
    let part = suspense("wait", async { photos });
    Ok(serde_json::to_string(&rsc.render(part).await?)?)
}

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
        ])
        .with_routing(|routing, _| {
            routing.web(|route: &mut laravel::routing::Router| {
                route.get("/", page);
                route.get("/slow", slow);
            });
        })
        .with_middleware(|middleware, _| {
            middleware.append(FindCalls);
            middleware.web(|web| {
                web.prepend(StoredPages);
                web.append(CheckCalls(PreventRequestForgery::new()));
                web.append(RscMiddleware::new("test", ""));
            });
        })
        .create()
}

/// The arguments in the id that React gets.
fn bound(flight: &str) -> Vec<String> {
    let plain = flight.replace('\\', "");
    let (_, rest) = plain.split_once(" [\"").unwrap();
    let (arguments, _) = rest.split_once("\"]").unwrap();
    arguments.split("\",\"").map(ToOwned::to_owned).collect()
}

#[laravel::test(app = app)]
async fn only_the_server_can_make_one(app: Application) {
    let (one, two) = app
        .scope(async || {
            let one = remove.bind(Sealed(7)).bind(Sealed(9));
            let two = show.bind(Sealed(7)).bind(Sealed(9));
            let flight = async |props: Props| render_to_string(el("form", props, ())).await;
            (
                flight(Props::new().with("action", one)).await,
                flight(Props::new().with("action", two)).await,
            )
        })
        .await;
    let (one, two) = (bound(&one), bound(&two));
    assert_eq!(one.len(), 2);
    let id = format!("{}::remove", module_path!());
    let call = async |arguments: Vec<serde_json::Value>| {
        app.post(format!("/?_rsc_action={id}"))
            .json(arguments)
            .header("x-rsc-action", "1")
            .header("Sec-Fetch-Site", "same-origin")
            .await
    };
    let of = |text: &String| serde_json::Value::from(text.clone());
    call(vec![of(&one[0]), of(&one[1])])
        .await
        .assert_ok()
        .assert_see("709");
    // Not one that is written by hand, of another argument, or of another action.
    for arguments in [
        vec![7.into(), 9.into()],
        vec![of(&one[1]), of(&one[0])],
        vec![of(&two[0]), of(&two[1])],
        vec!["7".into(), of(&one[1])],
    ] {
        call(arguments).await.assert_status(422);
    }
}

#[action]
async fn broken(_cx: ActionContext) -> laravel::Result<()> {
    Err(laravel::Error::msg("no database"))
}

#[laravel::test(app = app)]
async fn the_hook_hears_which_action_failed(app: Application) {
    static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());
    on_request_error(|error, at| {
        if at.url == "/slow" {
            return;
        }
        let text = format!(
            "{} {} {:?} {:?} {error}",
            at.kind, at.url, at.route, at.action
        );
        TOLD.lock().unwrap().push(text);
    });
    let id = format!("{}::broken", module_path!());
    let call = app.post(format!("/?_rsc_action={id}"));
    let call = call.json(serde_json::json!([])).header("x-rsc-action", "1");
    call.header("Sec-Fetch-Site", "same-origin")
        .await
        .assert_server_error();
    assert_eq!(
        *TOLD.lock().unwrap(),
        [format!("action / Some(\"/\") Some(\"{id}\") no database")]
    );
}

#[laravel::test(app = app)]
async fn the_hook_hears_where_a_slow_part_failed(app: Application) {
    static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());
    on_request_error(|error, at| {
        if at.url == "/slow" {
            TOLD.lock().unwrap().push(error.to_string());
        }
    });
    let page = app.get("/slow").header("User-Agent", "Googlebot").await;
    page.assert_ok();
    let told = TOLD.lock().unwrap();
    let [error] = &**told else { panic!("{told:?}") };
    assert!(
        error.contains("no photos, in ") && error.contains("sealed.rs:"),
        "{error}"
    );
}

#[test]
fn it_is_only_for_an_action() {
    assert!(serde_json::to_string(&Sealed(1))
        .unwrap_err()
        .to_string()
        .contains("an argument of an action"));
}
