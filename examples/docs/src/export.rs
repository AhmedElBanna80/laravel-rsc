use inertia_rsc::export_pages_under;
use laravel::console::{command, Console};

use crate::chapters::{at, site_path};

/// Write this site as files, for a host without a server. The search needs the server, and is not in it.
/// For a host that has it at `/laravel-rsc/`, set `SITE_PATH` and `ASSET_URL` to `/laravel-rsc`.
#[command("site:export")]
pub async fn export(
    /// Where to write them. It must be new or empty.
    folder: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let app = crate::configure().create();
    app.boot().await?;
    let others = [at("/sitemap.xml"), at("/robots.txt")];
    let pages = export_pages_under(
        &app,
        site_path(),
        &folder,
        &others.each_ref().map(String::as_str),
    )
    .await?;
    console.info(format!("Wrote {} pages into {folder}.", pages.len()));
    Ok(())
}
