// PROTOTYPE. The venues page again, for the two-request experiment at /slow.
// Every <Suspense> names a client component, <Loading>, as its fallback.
// The first request sends that component in place of the slow part; a second
// request brings the slow part. See `slow` in src/main.rs.
use rust_rsc::Node;

use crate::data::{self, Venue};

pub fn slow_page(query: &str) -> Node {
    let venues = data::search(query);

    <main className="page">
        <header className="page-header">
            <h1>Wedding venues (slow parts load second)</h1>
            <p className="muted">The page answers at once. Reviews and availability arrive in a second request.</p>
            <SearchBox query={query} />
        </header>
        <VenueGrid venues={&venues} />
        <aside className="availability">
            <Suspense key={query} fallback={<Loading label="Checking availability this weekend" />}>
                {availability(venues).await}
            </Suspense>
        </aside>
    </main>
}

struct VenueGridProps<'a> {
    venues: &'a [&'static Venue],
}

fn VenueGrid(props: VenueGridProps) -> Node {
    if props.venues.is_empty() {
        return <p className="empty">No venues match your search.</p>;
    }
    <section className="grid">
        {props.venues.iter().map(|v| <VenueCard key={v.id} venue={v} />)}
    </section>
}

struct VenueCardProps {
    venue: &'static Venue,
}

fn VenueCard(VenueCardProps { venue }: VenueCardProps) -> Node {
    <article className="card">
        <header>
            <h2>{venue.name}</h2>
            <FavoriteButton name={venue.name} />
        </header>
        <p className="muted">{format!("{} · up to {} guests", venue.city, venue.capacity)}</p>
        <Suspense fallback={<Loading label="Loading reviews" />}>
            {reviews(venue).await}
        </Suspense>
    </article>
}

async fn reviews(venue: &'static Venue) -> Node {
    let reviews = data::reviews(venue).await;
    <p className="rating">{format!("★ {:.1} · {} reviews", reviews.average, reviews.count)}</p>
}

async fn availability(venues: Vec<&'static Venue>) -> Node {
    let free = data::free_this_weekend(venues).await;
    <section>
        <h2>Free this weekend</h2>
        {if free.is_empty() {
            <p className="muted">None of these venues is free this weekend.</p>
        } else {
            <ul>{free.iter().map(|v| <li key={v.id}>{v.name}</li>)}</ul>
        }}
    </section>
}
