// Slow parts that fail. The reviews service answers again after `until`.
use std::time::{Duration, SystemTime};

use inertia_rsc::Node;

/// The failure stays inside the client component around it.
pub fn contained(until: SystemTime) -> Node {
    <article className="card">
        <h2>Contained</h2>
        <FavoriteButton name="Contained" />
        <ReviewsError>
            <Suspense fallback={<p className="muted">Loading reviews…</p>}>
                <Reviews until={until} />
            </Suspense>
        </ReviewsError>
    </article>
}

/// Nothing contains the failure, so `<Rsc>` does.
pub fn uncontained(until: SystemTime) -> Node {
    <article className="card">
        <h2>Uncontained</h2>
        <Suspense fallback={<p className="muted">Loading reviews…</p>}>
            <Reviews until={until} />
        </Suspense>
    </article>
}

/// Without slow parts, so a refresh brings exactly the same.
pub fn fragile() -> Node {
    <ReviewsError><Fragile /></ReviewsError>
}

struct ReviewsProps {
    until: SystemTime,
}

async fn Reviews(ReviewsProps { until }: ReviewsProps) -> Result<Node, String> {
    tokio::time::sleep(Duration::from_millis(300)).await;
    if SystemTime::now() < until {
        return Err("reviews database refused password hunter2".into());
    }
    Ok(<p className="rating">★ 4.8</p>)
}
