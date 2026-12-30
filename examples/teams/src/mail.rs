use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::url;

use crate::models::{Invitation, Team, User};

#[derive(Mailable)]
#[mail(subject = "An invitation to a team", view = "mail.invitation")]
pub struct Invited {
    pub from: String,
    pub team: String,
    pub url: String,
}

impl Invited {
    /// Whoever has the link may accept, so only the email has it: the owner of the team does not see it.
    pub fn new(from: &User, team: Team, invitation: &Invitation) -> laravel::Result<Self> {
        Ok(Self {
            from: from.name.clone(),
            team: team.name,
            url: url::temporary_signed_route(
                crate::invitation,
                Invitation::DAYS.days(),
                invitation.id,
            )?,
        })
    }
}
