//! A small movie site: search, genres, reviews, and two ratings, like and like very much.
//! `data.rs` and `pages.rsx` show how data and components are cached.
mod actions;
mod ask;
mod data;
mod seeder;
#[cfg(test)]
mod tests;
inertia_rsc::rsx_mod!(pages);

use std::process::ExitCode;

use inertia_rsc::{page_query, Rsc};
use laravel::axum::extract::Query;
use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::Throttle;
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;
use laravel::rate_limit::Limit;

laravel::db::migrations!(fn migrations = "database/migrations");

struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {}

#[page_query("/")]
#[derive(Clone)]
pub struct Search {
    #[default]
    pub q: String,
    #[default]
    pub genre: String,
    #[default]
    pub sort: data::Sort,
}

async fn movies(rsc: Rsc, Query(search): Query<Search>) -> laravel::Result<Page> {
    let genres = data::genres().await?;
    // Also because the genre is part of a key in the cache.
    if !search.genre.is_empty() && !genres.contains(&search.genre) {
        return Err(laravel::abort(404));
    }
    let found = data::search(&search.genre, search.q.trim(), search.sort).await?;
    let content = rsc.render(pages::movies(&search, &genres, &found)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

async fn movie(rsc: Rsc, session: Session, Params(id): Params<i64>) -> laravel::Result<Page> {
    let movie = data::movie(id).await?;
    let visitor = actions::visitor(&session);
    let content = rsc.render(pages::movie(&movie, visitor)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

#[derive(serde::Deserialize)]
struct Question {
    #[serde(default)]
    question: String,
}

async fn ask(rsc: Rsc, Query(asked): Query<Question>) -> laravel::Result<Page> {
    let question: String = asked.question.trim().chars().take(ask::LONGEST).collect();
    let content = rsc.render(pages::ask(question)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}

/// Of all visitors, on one day.
const QUESTIONS: u32 = 2_000;

fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_seeders(|seeders, _| {
            seeders.discover(env!("CARGO_CRATE_NAME"));
        })
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/", movies);
                route.get("/movies/{id}", movie);
                // A question costs time or money: limits for each visitor, and one for all of them. That one comes last, so
                // that what the others refuse does not count for everyone.
                route
                    .get("/ask", ask)
                    .middleware(
                        Throttle::per_minute(20)
                            .and(Limit::per_day(200))
                            .bucket("ask"),
                    )
                    .middleware(Throttle::per_day(QUESTIONS).bucket("ask-all").global());
            });
        })
        .with_middleware(|middleware, _| {
            inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
        })
}

fn main() -> ExitCode {
    configure().run()
}
