use laravel::testing::prelude::*;

use inertia_rsc::testing;
use laravel::broadcast;

use crate::actions::{self, FormState};
use crate::live::TeamChanged;
use crate::models::{Member, Task, Team, User};
use crate::seeder;
use inertia_rsc::Sealed;

fn app() -> Application {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("INERTIA_SSR", "false"),
            ("SESSION_DRIVER", "memory"),
            // To allow someone to listen takes its key. Nothing answers at this address.
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "teams"),
            ("REVERB_APP_KEY", "key"),
            ("REVERB_APP_SECRET", "secret"),
            ("REVERB_HOST", "127.0.0.1"),
            ("REVERB_PORT", "1"),
            ("REVERB_SCHEME", "http"),
        ])
        .refresh_database()
        .seed_once(seeder::database)
        .create()
}

async fn user(name: &str) -> User {
    let user = User::query().filter(User::name.eq(name)).first().await;
    user.unwrap().unwrap()
}

async fn team(name: &str) -> i64 {
    let team = Team::query().filter(Team::name.eq(name)).first().await;
    team.unwrap().unwrap().id
}

async fn task(title: &str) -> Task {
    let task = Task::query().filter(Task::title.eq(title)).first().await;
    task.unwrap().unwrap()
}

const START: FormState = FormState { errors: None };

#[laravel::test(app = app)]
async fn a_team_of_others_does_not_exist(app: Application) {
    let (robin, garden, kitchen) = (
        user("Robin").await,
        team("Garden").await,
        team("Kitchen").await,
    );
    app.get(format!("/teams/{garden}"))
        .await
        .assert_redirect_to("/sign-in");
    let page = app.get(format!("/teams/{garden}")).acting_as(&robin).await;
    page.assert_ok().assert_see("Water the tomatoes");
    app.get(format!("/teams/{kitchen}"))
        .acting_as(&robin)
        .await
        .assert_not_found();
    let secret = task("A secret recipe").await.id;
    testing::action(&app, "/", actions::remove_task.bind(secret))
        .acting_as(&robin)
        .await
        .assert_not_found();
}

#[laravel::test(app = app)]
async fn a_role_says_what_someone_may_do(app: Application) {
    let garden = team("Garden").await;
    let page = format!("/teams/{garden}");
    let (tomatoes, fence) = (
        task("Water the tomatoes").await.id,
        task("Repair the fence").await.id,
    );
    let finish = |id: i64| testing::action(&app, &page, actions::finish_task.bind(id).bind(true));
    let add = || {
        let add = actions::add_task.bind(Sealed(garden)).bind(START);
        testing::submit(&app, &page, add, [("title", "Buy seeds")])
    };
    let invite = || {
        let invite = actions::add_member.bind(Sealed(garden)).bind(START);
        testing::submit(
            &app,
            &page,
            invite,
            [("email", "a@example.com"), ("role", "viewer")],
        )
    };
    finish(tomatoes).await.assert_unauthorized();

    let kim = user("Kim").await;
    finish(tomatoes).acting_as(&kim).await.assert_forbidden();
    add().acting_as(&kim).await.assert_forbidden();

    let sam = user("Sam").await;
    finish(tomatoes).acting_as(&sam).await.assert_forbidden();
    finish(fence).acting_as(&sam).await.assert_ok();
    add().acting_as(&sam).await.assert_ok();
    invite().acting_as(&sam).await.assert_forbidden();
    assert!(task("Repair the fence").await.done && !task("Water the tomatoes").await.done);

    let answer = testing::answer(&invite().acting_as(&user("Robin").await).await);
    assert_eq!(
        answer.result["errors"]["email"][0],
        "Nobody has an account with this address."
    );
}

#[laravel::test(app = app)]
async fn the_page_only_offers_what_is_allowed(_app: Application) {
    let garden = Team::find(team("Garden").await).await.unwrap().unwrap();
    for (name, forms, buttons) in [("Robin", 2, 2), ("Sam", 1, 1), ("Kim", 0, 0)] {
        let user = user(name).await;
        let member = Member::of(&user, garden.id).await.unwrap();
        // The two newest.
        let tasks = Task::query().filter(Task::team_id.eq(garden.id));
        let tasks = tasks.order_by(Task::id.desc()).limit(2).get();
        let tasks = tasks.await.unwrap();
        let page = crate::pages::team(&user, &member, &garden, &tasks, None);
        let page = testing::show(page.await.unwrap()).await.unwrap();
        assert_eq!(page.find_all("TextForm, MemberForm").len(), forms, "{name}");
        assert_eq!(page.find_all("TaskButtons").len(), buttons, "{name}");
        page.find(".people").assert_see("Kim Viewer");
    }
}

#[laravel::test(app = app)]
async fn signing_in_leads_to_the_page_that_was_asked_for(app: Application) {
    let page = format!("/teams/{}", team("Garden").await);
    let sent = app.get(&page).await;
    let sign_in = |password: &'static str| {
        let fields = [("email", "robin@example.com"), ("password", password)];
        testing::submit(&app, "/sign-in", actions::sign_in.bind(START), fields)
            .with_cookies_from(&sent)
    };
    let wrong = testing::answer(&sign_in("wrong").await).result;
    let message = "These credentials do not match our records.";
    assert_eq!(wrong["errors"]["email"][0], message);
    let to = testing::answer(&sign_in("password").await)
        .redirect
        .unwrap();
    assert!(to.ends_with(&page), "{to}");
}

#[laravel::test(app = app)]
async fn an_address_has_one_account(app: Application) {
    let sign_up = |email: &'static str, again: &'static str| {
        let fields = [
            ("name", "Ada"),
            ("email", email),
            ("password", "long enough"),
            ("password_confirmation", again),
        ];
        testing::submit(&app, "/sign-up", actions::sign_up.bind(START), fields)
    };
    let errors = testing::answer(&sign_up("robin@example.com", "different").await).result;
    assert!(
        errors["errors"]["email"].is_array() && errors["errors"]["password"].is_array(),
        "{errors}"
    );
    let answer = sign_up("ada@example.com", "long enough").await;
    assert_eq!(testing::answer(&answer).redirect.as_deref(), Some("/"));
    let home = app.get("/").with_cookies_from(&answer).await;
    home.assert_ok().assert_see("You are in no team yet");
}

#[laravel::test(app = app)]
async fn a_long_list_starts_at_the_first_row(app: Application) {
    let page = format!("/teams/{}?page=2", team("Garden").await);
    let page = app.get(&page).acting_as(&user("Robin").await).await;
    page.assert_ok().assert_see("Water the tomatoes");
}

#[laravel::test(app = app)]
async fn nobody_can_try_address_after_address(app: Application) {
    let robin = user("Robin").await;
    let garden = team("Garden").await;
    let add = || {
        let add = actions::add_member.bind(Sealed(garden)).bind(START);
        let fields = [("email", "nobody@example.com"), ("role", "viewer")];
        testing::submit(&app, "/", add, fields).acting_as(&robin)
    };
    for _ in 0..10 {
        let errors = testing::answer(&add().await).result;
        assert!(errors["errors"]["email"].is_array(), "{errors}");
    }
    let errors = testing::answer(&add().await).result;
    assert!(errors["errors"]["limit"].is_array(), "{errors}");
}

#[test]
fn the_typescript_interface_is_up_to_date() {
    inertia_rsc::check_typescript!();
}

#[laravel::test(app = app)]
async fn links_lead_to_a_page(app: Application) {
    inertia_rsc::check_links!(app);
}

#[laravel::test(app = app)]
async fn a_change_is_told_to_the_team_without_what_it_is(app: Application) {
    let (robin, garden) = (user("Robin").await, team("Garden").await);
    let told = broadcast::fake();
    let add = |title: &'static str| {
        let add = actions::add_task.bind(Sealed(garden)).bind(START);
        testing::submit(&app, "/", add, [("title", title)]).acting_as(&robin)
    };
    add("").await;
    told.assert_nothing_broadcasted();
    add("Buy seeds").await.assert_ok();
    told.assert_broadcasted_where::<TeamChanged>(|event| {
        event.channels == [format!("private-teams.{garden}")]
            && !event.payload.to_string().contains("Buy seeds")
    });
}

#[laravel::test(app = app)]
async fn only_an_owner_removes_someone_else(app: Application) {
    let (robin, sam) = (user("Robin").await, user("Sam").await);
    let garden = team("Garden").await;
    let member = async |person: &User| Member::of(person, garden).await;
    let (owner, editor) = (
        member(&robin).await.unwrap().id,
        member(&sam).await.unwrap().id,
    );
    let remove = |id| testing::action(&app, "/", actions::remove_member.bind(id));
    remove(owner).acting_as(&sam).await.assert_forbidden();
    remove(owner).acting_as(&robin).await.assert_forbidden();
    remove(editor).acting_as(&robin).await.assert_ok();
    assert!(member(&sam).await.is_err());
}

#[laravel::test(app = app)]
async fn only_the_team_may_listen(app: Application) {
    let (kim, garden, kitchen) = (
        user("Kim").await,
        team("Garden").await,
        team("Kitchen").await,
    );
    let listen = |team: i64| {
        let channel = format!("private-teams.{team}");
        app.post("/broadcasting/auth")
            .form([("socket_id", "1.1"), ("channel_name", channel.as_str())])
    };
    listen(garden).acting_as(&kim).await.assert_ok();
    listen(kitchen).acting_as(&kim).await.assert_forbidden();
    listen(garden).await.assert_forbidden();
}
