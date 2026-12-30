//! An ordinary business app: accounts, teams, roles and forms. `models.rs` says who may do what,
//! and both the pages and the actions ask it.
mod actions;
mod live;
mod mail;
mod models;
mod seeder;
#[cfg(test)]
mod tests;
inertia_rsc::rsx_mod!(pages);

use std::process::ExitCode;

use inertia_rsc::{LongList, Rsc};
use laravel::auth::{Authenticate, Authenticated, RedirectIfAuthenticated};
use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::ValidateSignature;
use laravel::inertia::{self, props, HttpResponse, Page};
use laravel::model;
use laravel::prelude::*;

use models::{Invitation, Member, Task, User};

laravel::db::migrations!(fn migrations = "database/migrations");

struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    /// So that the back button shows nothing after signing out: see `actions::sign_out`.
    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}

#[laravel::auth::page(login)]
async fn sign_in(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(pages::sign_in()).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn sign_up(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(pages::sign_up()).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

#[laravel::auth::page(home)]
pub async fn home(rsc: Rsc, Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let teams = models::teams_of(&user).await?;
    let content = rsc.render(pages::home(&user, &teams)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn team(
    rsc: Rsc,
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    list: LongList<20>,
    request: Request,
) -> laravel::Result<Result<Page, HttpResponse>> {
    let member = match Member::of(&user, id).await {
        // The page is open and asks for its live content again: someone took this visitor out of the team.
        Err(error)
            if error.status() == 404 && request.header("x-inertia-partial-component").is_some() =>
        {
            return Ok(Err(inertia::location("/")?));
        }
        member => member?,
    };
    let team = models::team(id).await?;
    let tasks = Task::query()
        .filter(Task::team_id.eq(id))
        .order_by(Task::id.desc())
        .simple_paginate(list.rows())
        .page(1)
        .await?;
    let more = list.more(tasks.has_more_pages());
    let page = pages::team(&user, &member, &team, tasks.items(), more).await?;
    let content = rsc.render(page).await?;
    let changes = inertia::on(&live::TeamChanged { team_id: id })?;
    let content = inertia::live(content, changes);
    Ok(Ok(inertia::render("Show", props! { content => content })))
}

/// A task alone. On the page of its team it opens in the `<Slot>` there, and follows changes like the page behind it.
async fn task(
    rsc: Rsc,
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Page> {
    let task = Task::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    Member::of(&user, task.team_id).await?;
    let author = User::find(task.user_id).await?;
    let content = if rsc.slot() == Some("task") {
        rsc.render(pages::task_panel(&task, author.as_ref()))
            .await?
    } else {
        rsc.render(pages::task(&user, &task, author.as_ref()))
            .await?
    };
    let changes = inertia::on(&live::TeamChanged {
        team_id: task.team_id,
    })?;
    let content = inertia::live(content, changes);
    Ok(inertia::render("Show", props! { content => content }))
}

/// The link in an email leads here: see `mail.rs`.
pub async fn invitation(
    rsc: Rsc,
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Page> {
    let page = match Invitation::open(id).await? {
        Some(invitation) => {
            let team = models::team(invitation.team_id).await?;
            pages::invitation(&user, &invitation, &team)
        }
        None => pages::no_invitation(&user),
    };
    let content = rsc.render(page).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_seeders(|seeders, _| {
            seeders.discover(env!("CARGO_CRATE_NAME"));
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
            auth.discover(env!("CARGO_CRATE_NAME")); // The pages for signing in and for home.
        })
        .with_routing(|routing, _| {
            routing.channels(live::channels);
            routing.web(|route: &mut Router| {
                route
                    .middleware(RedirectIfAuthenticated)
                    .group(|route: &mut Router| {
                        route.get("/sign-in", sign_in);
                        route.get("/sign-up", sign_up);
                    });
                route.middleware(Authenticate).group(|route: &mut Router| {
                    route.get("/", home);
                    route.get("/teams/{team}", team);
                    route.get("/tasks/{task}", task);
                    route
                        .get("/invitations/{invitation}", invitation)
                        .middleware(ValidateSignature);
                });
            });
        })
        .with_middleware(|middleware, _| {
            inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
        })
}

fn main() -> ExitCode {
    configure().run()
}
