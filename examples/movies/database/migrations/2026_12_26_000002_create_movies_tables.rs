use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("movies", |table| {
            table.id();
            table.string("title").unique();
            table.integer("year");
            table.string("genre").index();
            table.text("summary");
        })
        .await?;
    tx.schema()
        .create("reviews", |table| {
            table.id();
            table.foreign_id("movie_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("body");
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("ratings", |table| {
            table.id();
            table.foreign_id("movie_id").constrained().cascade_on_delete();
            table.string("visitor");
            table.string("score");
            table.unique(["movie_id", "visitor"]);
        })
        .await
}
