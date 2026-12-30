//! What a visitor can do. Each action finds out who asks, and asks the policy.
use inertia_rsc::{action, redirect, ActionContext, FieldErrors, FormData, Sealed};
use laravel::auth::{Auth, Authenticated, Authorizable};
use laravel::db;
use laravel::hash::Password;
use laravel::http::Redirect;
use laravel::model::{create, update};
use laravel::rate_limit::Limit;
use laravel::validation::Validate;
use serde::{Deserialize, Serialize};

use crate::live;
use crate::models::{self, Member, Role, Task, TeamPolicy, User};

#[inertia_rsc::typescript]
#[derive(Serialize, Deserialize)]
pub struct FormState {
    pub errors: Option<FieldErrors>,
}

impl From<FieldErrors> for FormState {
    fn from(errors: FieldErrors) -> Self {
        FormState {
            errors: Some(errors),
        }
    }
}

const SAVED: FormState = FormState { errors: None };

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct SignIn {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
}

#[action]
pub async fn sign_in(
    cx: ActionContext,
    _before: FormState,
    form: FormData,
) -> laravel::Result<FormState> {
    let form = match form.check::<SignIn>().await? {
        Ok(form) => form,
        Err(errors) => return Ok(errors.into()),
    };
    let auth = cx.extract::<Auth<User>>().await?;
    let attempt = auth.attempt(&form.email, &form.password).await;
    if let Err(errors) = FieldErrors::catch(attempt)? {
        return Ok(errors.into());
    }
    redirect(Redirect::intended(crate::home, ()))
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct SignUp {
    #[validate(required, max_length(60))]
    name: String,
    #[validate(required, email, unique(User::email))]
    email: String,
    #[validate(required, min_length(8), confirmed)]
    password: Password,
    #[allow(dead_code)]
    password_confirmation: Password,
}

#[action]
pub async fn sign_up(
    cx: ActionContext,
    _before: FormState,
    form: FormData,
) -> laravel::Result<FormState> {
    let form = match form.check::<SignUp>().await? {
        Ok(form) => form,
        Err(errors) => return Ok(errors.into()),
    };
    // It says which addresses have an account, so nobody may try many.
    if let Err(errors) = FieldErrors::catch(cx.limit(Limit::per_minute(10)).await)? {
        return Ok(errors.into());
    }
    let created = create!(User {
        name: form.name,
        email: form.email,
        password: form.password,
    });
    let user = match created.await {
        Ok(user) => user,
        // Someone else was faster, after `unique` had looked.
        Err(error) if db::is_unique_violation(&error) => {
            let errors = FieldErrors::default().with("email", "The email has already been taken.");
            return Ok(errors.into());
        }
        Err(error) => return Err(error),
    };
    let auth = cx.extract::<Auth<User>>().await?;
    auth.login(&user).await?;
    redirect("/")
}

#[action]
pub async fn sign_out(cx: ActionContext) -> laravel::Result<()> {
    cx.extract::<Auth<User>>().await?.logout().await?;
    cx.clear_history()?; // Else the back button still shows the pages of before.
    redirect("/sign-in")
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct NewTeam {
    #[validate(required, max_length(60))]
    name: String,
}

#[action]
pub async fn add_team(
    cx: ActionContext,
    _before: FormState,
    form: FormData,
) -> laravel::Result<FormState> {
    let Authenticated(user) = cx.extract::<Authenticated<User>>().await?;
    match form.check::<NewTeam>().await? {
        Ok(new) => {
            let team = models::new_team(&new.name, &user).await?;
            redirect(format!("/teams/{}", team.id))
        }
        Err(errors) => Ok(errors.into()),
    }
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct NewTask {
    #[validate(required, max_length(120))]
    title: String,
}

/// The team is sealed, but what the visitor may do in it can have changed since.
#[action]
pub async fn add_task(
    cx: ActionContext,
    Sealed(team): Sealed<i64>,
    _before: FormState,
    form: FormData,
) -> laravel::Result<FormState> {
    let Authenticated(user) = cx.extract::<Authenticated<User>>().await?;
    let member = Member::of(&user, team).await?;
    user.authorize(TeamPolicy::add_task, &member).await?;
    match form.check::<NewTask>().await? {
        Ok(new) => {
            create!(Task {
                team_id: team,
                user_id: user.id,
                title: new.title,
                done: false,
            })
            .await?;
            live::changed(team).await;
            Ok(SAVED)
        }
        Err(errors) => Ok(errors.into()),
    }
}

async fn task_to_change(cx: &ActionContext, id: i64) -> laravel::Result<Task> {
    let Authenticated(user) = cx.extract::<Authenticated<User>>().await?;
    let task = Task::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let member = Member::of(&user, task.team_id).await?;
    user.authorize(TeamPolicy::change_task, (&member, &task))
        .await?;
    Ok(task)
}

#[action]
pub async fn finish_task(cx: ActionContext, id: i64, done: bool) -> laravel::Result<()> {
    let mut task = task_to_change(&cx, id).await?;
    update!(task { done: done }).await?;
    live::changed(task.team_id).await;
    Ok(())
}

#[action]
pub async fn remove_task(cx: ActionContext, id: i64) -> laravel::Result<()> {
    let task = task_to_change(&cx, id).await?;
    let team = task.team_id;
    task.delete().await?;
    live::changed(team).await;
    Ok(())
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct Invitation {
    #[validate(required, email)]
    email: String,
    role: Role,
}

/// An owner adds someone at once, and learns that this person has an account. Where that is not all right, send an
/// invitation by email instead, and say the same to the owner whether there is an account or not.
#[action]
pub async fn add_member(
    cx: ActionContext,
    Sealed(team): Sealed<i64>,
    _before: FormState,
    form: FormData,
) -> laravel::Result<FormState> {
    let Authenticated(user) = cx.extract::<Authenticated<User>>().await?;
    let member = Member::of(&user, team).await?;
    user.authorize(TeamPolicy::manage, &member).await?;
    let new = match form.check::<Invitation>().await? {
        Ok(new) => new,
        Err(errors) => return Ok(errors.into()),
    };
    if let Err(errors) = FieldErrors::catch(cx.limit(Limit::per_minute(10)).await)? {
        return Ok(errors.into());
    }
    let problem = |text: &str| Ok(FieldErrors::default().with("email", text).into());
    let Some(person) = User::query()
        .filter(User::email.eq(&new.email))
        .first()
        .await?
    else {
        return problem("Nobody has an account with this address.");
    };
    let same = Member::team_id.eq(team) & Member::user_id.eq(person.id);
    let member = Member::first_or_create(same, create!(Member { role: new.role, .. }));
    if !member.found_or_created().await?.was_created() {
        return problem("This person is in the team already.");
    }
    live::changed(team).await;
    cx.flash("message", format!("{} is in the team now.", person.name))?;
    Ok(SAVED)
}

#[action]
pub async fn remove_member(cx: ActionContext, id: i64) -> laravel::Result<()> {
    let Authenticated(user) = cx.extract::<Authenticated<User>>().await?;
    let person = Member::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let member = Member::of(&user, person.team_id).await?;
    user.authorize(TeamPolicy::remove_member, (&member, &person))
        .await?;
    let team = person.team_id;
    db::transaction(async |_| {
        person.delete().await?;
        // Two owners may remove each other at the same moment.
        let owners = Member::team_id.eq(team) & Member::role.eq(Role::Owner);
        let left = Member::query().filter(owners).count().await?;
        laravel::abort_if(left == 0, 409)
    })
    .await?;
    live::changed(team).await;
    Ok(())
}
