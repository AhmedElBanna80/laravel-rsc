//! A small movie site: search, genres, reviews, and two ratings, like and like very much.
//! `data.rs` and `pages.rsx` show how data and components are cached.
mod actions;
mod data;
mod seeder;
#[cfg(test)]
mod tests;
inertia_rsc::rsx_mod!(pages);

use std::process::ExitCode;

use inertia_rsc::Rsc;
use laravel::axum::extract::Query;
use laravel::foundation::ApplicationBuilder;
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;

laravel::db::migrations!(fn migrations = "database/migrations");

struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {}

#[derive(serde::Deserialize)]
pub struct Search {
    #[serde(default)]
    q: String,
    #[serde(default)]
    genre: String,
    #[serde(default)]
    sort: data::Sort,
}

async fn movies(rsc: Rsc, Query(search): Query<Search>) -> laravel::Result<Page> {
    let genres = data::genres().await?;
    // Also because the genre is part of a key in the cache.
    if !search.genre.is_empty() && !genres.contains(&search.genre) {
        return Err(laravel::abort(404));
    }
    let found = data::search(&search.genre, search.q.trim(), search.sort).await?;
    let content = rsc.render(pages::movies(&search, &genres, &found)).await?;
    Ok(inertia::render(
        "Show",
        props! { title => "Movies", content => content },
    ))
}

async fn movie(rsc: Rsc, session: Session, Params(id): Params<i64>) -> laravel::Result<Page> {
    let movie = data::movie(id).await?;
    let mine = match actions::visitor(&session) {
        Some(visitor) => data::score_of(&visitor, id).await?,
        None => None,
    };
    let content = rsc.render(pages::movie(&movie, mine)).await?;
    Ok(inertia::render(
        "Show",
        props! { title => movie.title, content => content },
    ))
}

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
            });
        })
        .with_middleware(|middleware, _| {
            inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
        })
}

fn main() -> ExitCode {
    configure().run()
}
