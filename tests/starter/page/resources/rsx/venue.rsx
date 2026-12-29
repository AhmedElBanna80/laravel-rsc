use inertia_rsc::Node;

pub fn page() -> Node {
    <main>
        <h1>Kasteel</h1>
        <FavoriteButton name="Kasteel" />
        <Suspense fallback={<p>Loading reviews…</p>}>
            {reviews().await}
        </Suspense>
    </main>
}

async fn reviews() -> Node {
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    <p className="reviews">212 reviews</p>
}
