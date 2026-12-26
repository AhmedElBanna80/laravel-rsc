// One venue of the comparison page. The page has two of these, each a prop of
// its own.
use inertia_rsc::Node;

use crate::data::{self, Venue};

pub fn venue(venue: &'static Venue, rendered: u64) -> Node {
    <article className="card">
        <header>
            <h2>{venue.name}</h2>
            <FavoriteButton name={venue.name} />
        </header>
        <p className="muted">{format!("{} · up to {} guests", venue.city, venue.capacity)}</p>
        <Suspense fallback={<p className="rating muted">Loading reviews…</p>}>
            {reviews(venue).await}
        </Suspense>
        <small className="rendered muted">{format!("Version {rendered}")}</small>
    </article>
}

async fn reviews(venue: &'static Venue) -> Node {
    let reviews = data::reviews(venue).await;
    <p className="rating">{format!("★ {:.1} · {} reviews", reviews.average, reviews.count)}</p>
}
