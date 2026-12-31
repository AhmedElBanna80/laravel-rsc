use inertia_rsc::export_pages;
use laravel::console::{command, Console};

/// Write this site as files, for a host without a server. The search needs the server, and is not in it.
#[command("site:export")]
pub async fn export(
    /// Where to write them. It must be new or empty.
    folder: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let app = crate::configure().create();
    app.boot().await?;
    let pages = export_pages(&app, &folder, &["/sitemap.xml", "/robots.txt"]).await?;
    console.info(format!("Wrote {} pages into {folder}.", pages.len()));
    Ok(())
}
