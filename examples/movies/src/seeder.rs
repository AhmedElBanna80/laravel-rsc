//! `movies db:seed`: the movies, and a few opinions. It can run again.
use laravel::db::{self, seeder};

use crate::data::{self, Score};

const MOVIES: [(&str, i64, &str, &str); 12] = [
    ("Alien", 1979, "Science fiction", "The crew of a cargo ship answers a call from an empty planet, and brings something back on board."),
    ("Amélie", 2001, "Comedy", "A shy waitress in Paris arranges small moments of happiness for others, and forgets about her own."),
    ("Arrival", 2016, "Science fiction", "A linguist has to learn the language of visitors from space before the world loses its patience."),
    ("Casablanca", 1942, "Drama", "In wartime Morocco a café owner meets the woman who once left him, and her husband needs his help."),
    ("Groundhog Day", 1993, "Comedy", "A bad-tempered weatherman wakes up on the same day again and again, until he learns to use it."),
    ("Heat", 1995, "Crime", "A careful thief and a tireless detective find out how much they have in common."),
    ("Knives Out", 2019, "Crime", "A famous writer is dead, everyone in the family lies, and only the nurse cannot."),
    ("Parasite", 2019, "Drama", "A poor family finds work, one by one, in the house of a rich one."),
    ("Spirited Away", 2001, "Animation", "A girl has to work in a bathhouse for spirits to win back her parents and her name."),
    ("The Iron Giant", 1999, "Animation", "A boy hides a huge robot from an army that is afraid of it."),
    ("The Matrix", 1999, "Science fiction", "An office worker learns that his world is a program, and that he can bend its rules."),
    ("Toy Story", 1995, "Animation", "A cowboy doll is no longer the favourite toy when a space ranger arrives."),
];

const REVIEWS: [(&str, &str, &str); 5] = [
    (
        "Alien",
        "Robin",
        "Still the most frightening corridor in space.",
    ),
    (
        "Arrival",
        "Sam",
        "Quiet, clever, and it made me call my mother.",
    ),
    (
        "Knives Out",
        "Alex",
        "Every clue is in plain sight. I missed them all.",
    ),
    (
        "Spirited Away",
        "Robin",
        "I notice something new in the bathhouse every time.",
    ),
    (
        "Spirited Away",
        "Kim",
        "The train over the water is my favourite scene of any movie.",
    ),
];

const RATINGS: [(&str, &str, Score); 6] = [
    ("Spirited Away", "robin", Score::LikeVeryMuch),
    ("Spirited Away", "kim", Score::LikeVeryMuch),
    ("Arrival", "sam", Score::LikeVeryMuch),
    ("Arrival", "robin", Score::Like),
    ("Knives Out", "alex", Score::LikeVeryMuch),
    ("Alien", "robin", Score::Like),
];

#[seeder(default)]
pub async fn database() -> laravel::Result<()> {
    let filled = db::query!("SELECT COUNT(*) FROM movies")
        .scalar::<i64>()
        .await?;
    if filled.unwrap_or(0) > 0 {
        return Ok(());
    }
    for (title, year, genre, summary) in MOVIES {
        db::query!("INSERT INTO movies (title, year, genre, summary) VALUES ({title}, {year}, {genre}, {summary})")
            .insert()
            .await?;
    }
    for (title, name, body) in REVIEWS {
        data::review(id(title).await?, name, body).await?;
    }
    for (title, visitor, score) in RATINGS {
        data::rate(visitor, id(title).await?, Some(score)).await?;
    }
    Ok(())
}

pub async fn id(title: &str) -> laravel::Result<i64> {
    let id = db::query!("SELECT id FROM movies WHERE title = {title}");
    id.scalar().await?.ok_or_else(|| laravel::abort(404))
}
