//! Open pages of a team fetch their content again when someone changes it.
use laravel::auth::Authenticated;
use laravel::broadcast::{self, Channels};
use laravel::event::Event;
use laravel::prelude::*;

use crate::models::{Member, User};

/// It says that something has changed, not what: who has left the team may still listen for a while, and the page itself
/// asks who is looking.
#[derive(Event)]
#[event(broadcast(private = "teams.{team_id}", immediately))]
pub struct TeamChanged {
    pub team_id: i64,
}

pub fn channels(channel: &mut Channels) {
    channel.private("teams.{team}", may_listen);
}

async fn may_listen(Params(team): Params<i64>, Authenticated(user): Authenticated<User>) -> bool {
    Member::of(&user, team).await.is_ok()
}

/// For everyone but the visitor who changed it: that page is fetched again anyway.
pub async fn changed(team_id: i64) {
    let sent = broadcast::event(TeamChanged { team_id }).to_others().await;
    if let Err(error) = sent {
        // What was changed is saved. The others see it with their next visit.
        laravel::report(error);
    }
}
