//! What a visitor can do. Anyone can call these with any arguments, so each one checks
//! its own input.
use inertia_rsc::{action, ActionContext, FieldErrors, FormData};
use laravel::session::Session;
use laravel::validation::Validate;
use serde::{Deserialize, Serialize};

use crate::data::{self, Score};

/// There are no accounts: a visitor is known by a random name in the session.
pub fn visitor(session: &Session) -> Option<String> {
    session.get("visitor")
}

/// Like a movie, like it very much, or take that back.
#[action]
pub async fn rate(cx: ActionContext, movie: i64, score: Option<Score>) -> laravel::Result<()> {
    let session = cx.extract::<Session>().await?;
    let visitor = visitor(&session).unwrap_or_else(|| {
        let new = laravel::str::random(20);
        session.put("visitor", &new);
        new
    });
    data::rate(&visitor, movie, score).await
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct NewReview {
    #[validate(required, max_length(60))]
    name: String,
    #[validate(required, max_length(1000))]
    body: String,
}

#[inertia_rsc::typescript]
#[derive(Serialize, Deserialize)]
pub struct ReviewState {
    pub errors: Option<FieldErrors>,
}

#[action]
pub async fn add_review(
    _cx: ActionContext,
    movie: i64,
    _before: ReviewState,
    form: FormData,
) -> laravel::Result<ReviewState> {
    match form.check::<NewReview>().await? {
        Ok(new) => {
            data::review(movie, &new.name, &new.body).await?;
            Ok(ReviewState { errors: None })
        }
        Err(errors) => Ok(ReviewState {
            errors: Some(errors),
        }),
    }
}
