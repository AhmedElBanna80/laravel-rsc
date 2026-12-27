//! What a cached component saves, for docs/measurements.md:
//! `cargo test --release -p inertia-rsc --test measure_cache -- --ignored --nocapture`
#![allow(non_snake_case)]
use std::future::Future;
use std::time::{Duration, Instant};

use inertia_rsc::rust_rsc::{client, el, list, render_to_string, Props};
use inertia_rsc::{cached, use_cache, Node};
use laravel::testing::prelude::*;
use laravel::Result;
use serde::{Deserialize, Serialize};

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "testing"), ("CACHE_STORE", "memory")])
        .create()
}

#[derive(Clone, Serialize, Deserialize)]
struct Row {
    id: u32,
    name: String,
    guests: u32,
    price: u32,
}

/// The table of examples/venues/resources/rsx/table.rsx.
fn table(rows: &[Row]) -> Node {
    let row = |row: &Row| {
        let button = Props::new().with("name", &row.name);
        let cells = (
            el("td", Props::new().with("className", "name"), &row.name),
            el("td", (), "Gent"),
            el("td", (), format!("up to {} guests", row.guests)),
            el("td", (), format!("€ {:.2}", f64::from(row.price) / 100.0)),
            el("td", (), client("FavoriteButton", button)),
        );
        el("tr", Props::new().with("key", row.id), cells)
    };
    el("table", (), el("tbody", (), list(rows.iter().map(row))))
}

async fn rows(count: u32) -> Result<Vec<Row>> {
    cached(
        &format!("rows:{count}"),
        ["rows"],
        1.hour(),
        async move || {
            let row = |id: u32| Row {
                id,
                name: format!("Venue number {id}"),
                guests: 40 + id * 7 % 200,
                price: 95_000 + id * 1_337 % 400_000,
            };
            Ok((1..=count).map(row).collect())
        },
    )
    .await
}

#[use_cache]
async fn Table(count: u32) -> Result<Node> {
    Ok(table(&rows(count).await?))
}

/// Many rows are read, few are shown.
#[use_cache]
async fn Total(count: u32) -> Result<Node> {
    total(count).await
}
async fn total(count: u32) -> Result<Node> {
    let rows = rows(count).await?;
    let sum: u64 = rows.iter().map(|row| u64::from(row.price)).sum();
    Ok(el("p", (), format!("{} venues, € {sum}", rows.len())))
}

async fn middle<F: Future<Output = Result<Node>>>(show: impl Fn() -> F) -> Duration {
    let mut times = Vec::new();
    for _ in 0..101 {
        let start = Instant::now();
        let html = render_to_string(show().await.unwrap()).await;
        times.push(start.elapsed());
        assert!(!html.is_empty());
    }
    times.sort();
    times[50]
}

#[laravel::test(app = app)]
#[ignore = "only for measuring"]
async fn measure(_app: Application) {
    for count in [10, 1000] {
        println!(
            "{count} rows: cached data {:?}, cached component {:?}",
            middle(|| async { Ok(table(&rows(count).await?)) }).await,
            middle(|| Table(count)).await,
        );
        println!(
            "one line about {count} rows: cached data {:?}, cached component {:?}",
            middle(|| total(count)).await,
            middle(|| Total(count)).await,
        );
    }
}
