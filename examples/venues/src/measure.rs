//! The same table twice, for `e2e/measure.mjs`: as a server component, and as an
//! ordinary Inertia page that gets the rows as a prop.
use inertia_rsc::Rsc;
use laravel::axum::extract::Query;
use laravel::inertia::{self, props, Page};

#[derive(serde::Deserialize)]
pub struct Size {
    rows: u32,
}

#[derive(serde::Serialize)]
pub struct Row {
    pub id: u32,
    pub name: String,
    pub city: &'static str,
    pub guests: u32,
    /// In cents.
    pub price: u32,
}

fn rows(count: u32) -> Vec<Row> {
    const CITIES: [&str; 5] = ["Gent", "Brugge", "Leuven", "Antwerpen", "Mechelen"];
    let row = |id: u32| Row {
        id,
        name: format!("Venue number {id}"),
        city: CITIES[id as usize % CITIES.len()],
        guests: 40 + id * 7 % 200,
        price: 95_000 + id * 1_337 % 400_000,
    };
    (1..=count).map(row).collect()
}

#[derive(serde::Deserialize)]
pub struct Start {
    to: String,
}

/// A page to navigate from.
pub async fn start(Query(start): Query<Start>) -> Page {
    inertia::render("MeasureStart", props! { to => start.to })
}

pub async fn rsc(rsc: Rsc, Query(size): Query<Size>) -> laravel::Result<Page> {
    let content = rsc.render(crate::table::table(&rows(size.rows))).await?;
    Ok(inertia::render("MeasureRsc", props! { content => content }))
}

pub async fn inertia(Query(size): Query<Size>) -> Page {
    inertia::render("MeasureInertia", props! { rows => rows(size.rows) })
}
