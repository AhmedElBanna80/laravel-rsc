// The venues page of rust-rsc's own example, written with JSX.
use rust_rsc::Node;

use crate::data::{self, Venue};

pub fn venues_page(query: &str) -> Node {
    let venues = data::search(query);
    let title = if query.is_empty() {
        "Wedding venues · rust-rsc".to_string()
    } else {
        format!("“{query}” · Wedding venues · rust-rsc")
    };

    <main className="page">
        <title>{title}</title>
        <header className="page-header">
            <h1>Wedding venues</h1>
            <p className="muted">Rendered in Rust, streamed to React.</p>
            <SearchBox
                query={query}
                ssrFallback={
                    <form method="get">
                        <input
                            className="search"
                            type="search"
                            name="q"
                            placeholder="Search by name or city"
                            aria-label="Search venues"
                            defaultValue={query}
                        />
                    </form>
                }
            />
        </header>
        <VenueGrid venues={&venues} />
        <aside className="availability">
            <Suspense key={query} fallback={<p className="muted">Checking availability this weekend…</p>}>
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
            <FavoriteButton
                name={venue.name}
                ssrFallback={<button className="favorite" disabled aria-label="Favorites are loading">♡</button>}
            />
        </header>
        <p className="muted">{format!("{} · up to {} guests", venue.city, venue.capacity)}</p>
        <Suspense fallback={<p className="rating muted">Loading reviews…</p>}>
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
