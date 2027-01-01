//! The movies, what visitors think of them, and what of that is cached.
//!
//! | Cached | Tag | After a visitor rates or reviews |
//! | --- | --- | --- |
//! | One movie | `movie:{id}` | `update_tag`: new at once |
//! | The component `Reviews` | `movie:{id}` | `update_tag`: new at once |
//! | The lists | `movies` | `update_tag`: new at once |
//! | The component `MostLoved` | `most-loved` | `revalidate_tag`: may be one visit late |
//!
//! The components are in `resources/rsx/pages.rsx`.
//!
//! Not cached: a typed search, because there is no end to what people type, and a
//! visitor's own rating, because it is of one visitor. That one is read once for each
//! request: both rating buttons ask for it.
use inertia_rsc::{
    cache_life, cache_tag, once_per_request, revalidate_tag, update_tag, use_cache, CacheLife,
};
use laravel::db;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// What a visitor thinks of a movie.
#[inertia_rsc::typescript]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Score {
    Like,
    LikeVeryMuch,
}

#[model]
pub struct Rating {
    pub id: i64,
    pub movie_id: i64,
    pub visitor: String,
    pub score: Score,
}

#[model]
#[derive(Deserialize)]
pub struct Review {
    pub id: i64,
    pub movie_id: i64,
    pub name: String,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A movie with its numbers.
#[derive(Clone, Debug, Serialize, Deserialize, db::FromRow)]
pub struct Movie {
    pub id: i64,
    pub title: String,
    pub year: i64,
    pub genre: String,
    pub summary: String,
    pub likes: i64,
    pub loves: i64,
    pub reviews: i64,
}

impl Movie {
    /// "Like very much" counts twice.
    fn points(&self) -> i64 {
        self.likes + 2 * self.loves
    }
}

#[inertia_rsc::typescript]
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    #[default]
    Title,
    Rating,
    Reviews,
}

#[use_cache]
pub async fn genres() -> laravel::Result<Vec<String>> {
    cache_tag("movies");
    cache_life(CacheLife::HOURS);
    db::query!("SELECT DISTINCT genre FROM movies ORDER BY genre")
        .select_as()
        .await
}

/// Movies of a genre, or of all genres when it is empty, that have the text in their
/// title or in a review. SQLite's `lower` only knows the letters a to z: "amélie" finds
/// Amélie, "AMÉLIE" does not.
pub async fn search(genre: &str, text: &str, sort: Sort) -> laravel::Result<Vec<Movie>> {
    let mut movies = if text.is_empty() {
        of_genre(genre.to_owned()).await?
    } else {
        select(genre, text).await?
    };
    match sort {
        Sort::Title => {}
        Sort::Rating => movies.sort_by_key(|movie| -movie.points()),
        Sort::Reviews => movies.sort_by_key(|movie| -movie.reviews),
    }
    Ok(movies)
}

#[use_cache]
async fn of_genre(genre: String) -> laravel::Result<Vec<Movie>> {
    cache_tag("movies");
    cache_life(10.minutes());
    select(&genre, "").await
}

async fn select(genre: &str, text: &str) -> laravel::Result<Vec<Movie>> {
    db::query!(
        "SELECT * FROM (
            SELECT movies.*,
                (SELECT COUNT(*) FROM ratings WHERE movie_id = movies.id AND score = 'like') AS likes,
                (SELECT COUNT(*) FROM ratings WHERE movie_id = movies.id AND score = 'like_very_much') AS loves,
                (SELECT COUNT(*) FROM reviews WHERE movie_id = movies.id) AS reviews
            FROM movies
        ) AS movies
        WHERE ({genre} = '' OR genre = {genre})
            AND ({text} = ''
                OR instr(lower(title), lower({text})) > 0
                OR EXISTS (
                    SELECT 1 FROM reviews
                    WHERE movie_id = movies.id AND instr(lower(body), lower({text})) > 0
                ))
        ORDER BY title"
    )
    .select_as()
    .await
}

pub async fn most_loved() -> laravel::Result<Vec<Movie>> {
    let mut movies = select("", "").await?;
    movies.retain(|movie| movie.points() > 0);
    movies.sort_by_key(|movie| -movie.points());
    movies.truncate(3);
    Ok(movies)
}

/// A movie that does not exist is a 404, and is not cached.
#[use_cache]
pub async fn movie(id: i64) -> laravel::Result<Movie> {
    cache_tag(movie_tag(id));
    cache_life(10.minutes());
    let mut movies = select("", "").await?;
    movies.retain(|movie| movie.id == id);
    movies.pop().or_abort(404)
}

pub async fn reviews(movie: i64) -> laravel::Result<Vec<Review>> {
    Review::query()
        .filter(Review::movie_id.eq(movie))
        .order_by(Review::id.desc())
        .get()
        .await
}

/// Three other movies of the same genre, the best first.
pub async fn similar(movie: Movie) -> laravel::Result<Vec<Movie>> {
    let mut movies = search(&movie.genre, "", Sort::Rating).await?;
    movies.retain(|other| other.id != movie.id);
    movies.truncate(3);
    Ok(movies)
}

#[once_per_request]
pub async fn score_of(visitor: String, movie: i64) -> laravel::Result<Option<Score>> {
    Rating::query()
        .filter(Rating::movie_id.eq(movie) & Rating::visitor.eq(visitor))
        .value(Rating::score)
        .await
}

/// `None` takes the rating back.
pub async fn rate(visitor: &str, id: i64, score: Option<Score>) -> laravel::Result<()> {
    movie(id).await?;
    if score_of(visitor.to_owned(), id).await? == score {
        return Ok(());
    }
    let mine = Rating::movie_id.eq(id) & Rating::visitor.eq(visitor);
    match score {
        Some(score) => {
            Rating::update_or_create(mine, create!(Rating { score, .. })).await?;
        }
        None => {
            Rating::query().filter(mine).delete().await?;
        }
    }
    changed(id).await
}

pub async fn review(id: i64, name: &str, body: &str) -> laravel::Result<()> {
    movie(id).await?;
    create!(Review {
        movie_id: id,
        name,
        body
    })
    .await?;
    changed(id).await
}

async fn changed(movie: i64) -> laravel::Result<()> {
    update_tag(&movie_tag(movie)).await?;
    update_tag("movies").await?;
    revalidate_tag("most-loved").await
}

pub fn movie_tag(id: i64) -> String {
    format!("movie:{id}")
}
