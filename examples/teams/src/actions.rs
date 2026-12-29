//! What a visitor can do. Each action finds out who asks, and asks the policy.
use inertia_rsc::{action, redirect, ActionContext, FieldErrors, FormData, Sealed};
use laravel::auth::{Auth, Authenticated, Authorizable};
use laravel::hash::Password;
use laravel::http::Redirect;
use laravel::model::{create, update};
use laravel::validation::Validate;
use serde::{Deserialize, Serialize};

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
    let user = create!(User {
        name: form.name,
        email: form.email,
        password: form.password,
    })
    .await?;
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
    update!(task { done: done }).await
}

#[action]
pub async fn remove_task(cx: ActionContext, id: i64) -> laravel::Result<()> {
    task_to_change(&cx, id).await?.delete().await?;
    Ok(())
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct Invitation {
    #[validate(required, email)]
    email: String,
    role: Role,
}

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
    let problem = |text: &str| Ok(FieldErrors::default().with("email", text).into());
    let Some(person) = User::query()
        .filter(User::email.eq(&new.email))
        .first()
        .await?
    else {
        return problem("Nobody has an account with this address.");
    };
    if Member::of(&person, team).await.is_ok() {
        return problem("This person is in the team already.");
    }
    create!(Member {
        team_id: team,
        user_id: person.id,
        role: new.role,
    })
    .await?;
    cx.flash("message", format!("{} is in the team now.", person.name))?;
    Ok(SAVED)
}
