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
            <Reviews venue={venue} rendered={rendered} />
        </Suspense>
    </article>
}

struct ReviewsProps {
    venue: &'static Venue,
    rendered: u64,
}

/// An async component. The version is only in this slow part, so that a refresh
/// has to bring it.
async fn Reviews(ReviewsProps { venue, rendered }: ReviewsProps) -> Node {
    let reviews = data::reviews(venue).await;
    <>
        <p className="rating">{format!("★ {:.1} · {} reviews", reviews.average, reviews.count)}</p>
        <small className="rendered muted">{format!("Version {rendered}")}</small>
    </>
}
