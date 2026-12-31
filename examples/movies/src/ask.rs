//! Questions about the movies, answered by a language model with Laravel's AI.
//!
//! An answer is shown while the model writes it, and kept for an hour: then the same question, or going back to it, does not
//! ask again. An answer that the model could not end is not kept. When the visitor leaves before the end, the request to the model stops, and nothing is kept.
use futures_util::stream::{Stream, StreamExt};
use laravel::ai::{Agent, Event, FinishReason};
use laravel::cache;
use laravel::prelude::*;

use crate::data::{self, Movie, Sort};

/// The longest question, in characters.
pub const LONGEST: usize = 200;

fn key(question: &str) -> String {
    format!("answer:{question}")
}

pub async fn known(question: &str) -> laravel::Result<Option<String>> {
    cache::get(&key(question)).await
}

/// It knows these movies, and no others.
pub struct Guide {
    movies: Vec<Movie>,
}

impl Agent for Guide {
    type Output = String;

    fn instructions(&self) -> String {
        let mut instructions =
            "You answer questions of visitors of a movie site, in a few sentences of plain text. \
                                Speak only of these movies:"
                .to_owned();
        for movie in &self.movies {
            let Movie {
                title,
                year,
                summary,
                ..
            } = movie;
            instructions += &format!("\n- {title} ({year}): {summary}");
        }
        instructions
    }
}

pub async fn answer(
    question: &str,
) -> laravel::Result<impl Stream<Item = laravel::Result<Event>> + Send + use<>> {
    let movies = data::search("", "", Sort::Title).await?;
    let answer = Guide { movies }.prompt(question).max_tokens(1_000).stream();
    let key = key(question);
    // Laravel's `on_finish` does not run for a stream that is read event by event.
    Ok(answer.then(move |event| {
        let key = key.clone();
        async move {
            match &event {
                Ok(Event::Finished(answer)) if answer.finish_reason == FinishReason::Stop => {
                    // The visitor has the answer, also when it cannot be kept.
                    if let Err(error) = cache::put(&key, &answer.text, 1.hour()).await {
                        laravel::report(error);
                    }
                }
                _ => {} // Still being written, or cut off.
            }
            event
        }
    }))
}
