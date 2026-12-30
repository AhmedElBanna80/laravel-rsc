//! The data, and who may do what with it.
use laravel::auth::{policy, Authenticatable, RememberToken};
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Team {
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Editor,
    Viewer,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Owner => "Owner",
            Role::Editor => "Editor",
            Role::Viewer => "Viewer",
        }
    }
}

#[model]
pub struct Member {
    pub id: i64,
    pub team_id: i64,
    pub user_id: i64,
    pub role: Role,
}

impl Member {
    /// A team of others is "not found", so that nobody learns that it exists.
    pub async fn of(user: &User, team: i64) -> laravel::Result<Member> {
        let member = Member::query()
            .filter(Member::team_id.eq(team))
            .filter(Member::user_id.eq(user.id))
            .first()
            .await?;
        member.ok_or_else(|| laravel::abort(404))
    }
}

/// Someone who was asked to join, and has not answered yet.
#[model]
pub struct Invitation {
    pub id: i64,
    pub team_id: i64,
    pub email: String,
    pub role: Role,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Invitation {
    pub const DAYS: i64 = 7;

    /// The link stops working by itself, but the page behind it can be open for longer, and the middleware that checks the
    /// link does not guard the action on that page.
    pub async fn open(id: i64) -> laravel::Result<Option<Invitation>> {
        Invitation::query()
            .filter(Invitation::id.eq(id))
            .filter(Invitation::created_at.gt(Self::oldest()))
            .first()
            .await
    }

    pub async fn all_open(team: i64) -> laravel::Result<Vec<Invitation>> {
        Invitation::query()
            .filter(Invitation::team_id.eq(team))
            .filter(Invitation::created_at.gt(Self::oldest()))
            .order_by(Invitation::email.asc())
            .get()
            .await
    }

    fn oldest() -> Timestamp {
        laravel::now().timestamp() - (Self::DAYS * 24).hours()
    }
}

#[model]
pub struct Task {
    pub id: i64,
    pub team_id: i64,
    pub user_id: i64,
    pub title: String,
    pub done: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct TeamPolicy;

#[policy]
impl TeamPolicy {
    pub fn add_task(_user: &User, member: &Member) -> bool {
        member.role != Role::Viewer
    }

    pub fn change_task(user: &User, member: &Member, task: &Task) -> bool {
        member.role == Role::Owner || (member.role == Role::Editor && task.user_id == user.id)
    }

    pub fn manage(_user: &User, member: &Member) -> bool {
        member.role == Role::Owner
    }

    /// Not oneself: a team without an owner could not be changed any more.
    pub fn remove_member(user: &User, member: &Member, person: &Member) -> bool {
        member.role == Role::Owner && person.user_id != user.id
    }
}

#[derive(Clone, Debug, db::FromRow)]
pub struct TeamOfUser {
    pub id: i64,
    pub name: String,
    pub role: Role,
    pub open: i64,
}

pub async fn teams_of(user: &User) -> laravel::Result<Vec<TeamOfUser>> {
    let user = user.id;
    db::query!(
        "SELECT teams.id, teams.name, members.role,
            (SELECT COUNT(*) FROM tasks WHERE tasks.team_id = teams.id AND NOT tasks.done) AS open
        FROM teams JOIN members ON members.team_id = teams.id
        WHERE members.user_id = {user} ORDER BY teams.name"
    )
    .select_as()
    .await
}

pub async fn team(id: i64) -> laravel::Result<Team> {
    Team::find(id).await?.ok_or_else(|| laravel::abort(404))
}

#[derive(Clone, Debug, db::FromRow)]
pub struct Person {
    pub member: i64,
    pub user: i64,
    pub name: String,
    pub role: Role,
}

pub async fn people(team: i64) -> laravel::Result<Vec<Person>> {
    db::query!(
        "SELECT members.id AS member, users.id AS user, users.name, members.role
        FROM members JOIN users ON users.id = members.user_id
        WHERE members.team_id = {team} ORDER BY users.name"
    )
    .select_as()
    .await
}

pub async fn new_team(name: &str, owner: &User) -> laravel::Result<Team> {
    // Both or none: nobody could do anything with a team that has no owner.
    db::transaction(async |_| {
        let team = create!(Team { name: name }).await?;
        create!(Member {
            team_id: team.id,
            user_id: owner.id,
            role: Role::Owner,
        })
        .await?;
        Ok(team)
    })
    .await
}
