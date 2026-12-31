//! Pages as files, for a host without a server: `output: 'export'` in Next.js.
use std::fs;
use std::path::{Component, Path, PathBuf};

use laravel::axum::http::header::CONTENT_TYPE;
use laravel::axum::http::StatusCode;
use laravel::{Application, Result};
use serde_json::Value as Json;

use crate::files::decoded;
use crate::render::FIRST_FUNCTION;
use crate::stored::{addresses, Answered, Site};

/// Writes the pages of `#[stored_page]` into `folder`, which must be new or empty, with the files of `public`. Any host
/// that gives files can then show the site. Returns the addresses of the pages.
///
/// It writes the pages that [`store_pages`](crate::store_pages) makes: those whose route has no parameters, and those that
/// `#[stored_page(paths = …)]` names. `/films/1` becomes `films/1.html`, as in Next.js, and `films/1.json` for a visit by a
/// link. `others` are more addresses, such as `/sitemap.xml`. The page that the app has for an address that does not exist
/// becomes `404.html`.
///
/// Build the scripts first, and let Inertia's Node process run, or the pages have no HTML. Links start at the root of the
/// host: a site at `https://example.com/docs/` is not possible.
///
/// ```ignore
/// // `configure()` is what `main` runs.
/// async fn export() -> laravel::Result<()> {
///     let app = configure().create();
///     app.boot().await?;
///     inertia_rsc::export_pages(&app, "dist", &["/sitemap.xml", "/robots.txt"]).await?;
///     Ok(())
/// }
/// ```
///
/// # Errors
///
/// Fails when a page needs the app: a part of it waits for the visitor with [`connection`](crate::connection), it has an
/// action, or an `<Image>` that the app makes smaller. Also when a page fails, and when a file cannot be written.
pub async fn export_pages(
    app: &Application,
    folder: impl AsRef<Path>,
    others: &[&str],
) -> Result<Vec<String>> {
    let folder = folder.as_ref();
    let has_files = folder.is_dir() && fs::read_dir(folder)?.next().is_some();
    if has_files {
        return Err(laravel::Error::msg(format!(
            "the folder {} has files in it: old pages would stay among the new ones. Remove it first",
            folder.display()
        )));
    }
    let public = app.config().app.public_path("");
    if public.join("hot").exists() {
        return Err(laravel::Error::msg(
            "Vite's dev server runs, or did not end well (`public/hot` is there). Pages for a host need the built scripts",
        ));
    }
    // All of them first: without the last one, there is no site.
    let site = Site::of(app, true)?;
    let mut files = Vec::new();
    let paths = addresses(app).await?;
    for path in &paths {
        let (page, visit) = site.page(path).await?;
        needs_no_app(path, &visit)?;
        files.push((file_of(path, "html")?, page.1));
        files.push((file_of(path, "json")?, visit.1));
    }
    for path in others {
        let (parts, body) = site.ask(path, None).await?;
        if parts.status != StatusCode::OK {
            let status = parts.status;
            return Err(laravel::Error::msg(format!(
                "{path} was not written: it has status {status}"
            )));
        }
        files.push((relative(path)?, body));
    }
    let (parts, body) = site.ask("/404", None).await?;
    let html = parts
        .headers
        .get(CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"text/html"));
    if parts.status == StatusCode::NOT_FOUND && html {
        files.push((PathBuf::from("404.html"), body));
    }

    fs::create_dir_all(folder)?;
    if public.is_dir() {
        copy(&public, folder)?;
    }
    for (file, body) in files {
        let file = folder.join(file);
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, body)?;
    }
    Ok(paths)
}

/// `/films/1` is in the file `films/1.html`. A host decodes the address before it looks for the file.
fn file_of(path: &str, kind: &str) -> Result<PathBuf> {
    let path = path.trim_matches('/');
    relative(&format!(
        "{}.{kind}",
        if path.is_empty() { "index" } else { path }
    ))
}

fn relative(path: &str) -> Result<PathBuf> {
    let file = decoded(path.trim_start_matches('/')).map(PathBuf::from);
    file.filter(|file| {
        file.components()
            .all(|part| matches!(part, Component::Normal(_)))
    })
    .ok_or_else(|| laravel::Error::msg(format!("the address {path} cannot be the name of a file")))
}

/// What a page asks of the app later.
fn needs_no_app(path: &str, (_, visit): &Answered) -> Result<()> {
    let page: Json = serde_json::from_slice(visit)?;
    let props = page["props"].as_object().into_iter().flatten();
    for flight in props.filter_map(|(_, value)| value["flight"].as_str()) {
        // `/_image` is in images.rs, which not every app has.
        let needs = if has(flight, &format!("\"$h{FIRST_FUNCTION:x}\"")) {
            "an action"
        } else if has(flight, "\"/_image?") {
            "an `<Image>` that this app makes smaller. Give it a `loader`, or use `<img>`"
        } else {
            continue;
        };
        return Err(laravel::Error::msg(format!(
            "the page {path} cannot be a file, because it has {needs}"
        )));
    }
    Ok(())
}

/// Is there a string that starts with this? In a text about it, the quote has a `\` before it.
fn has(flight: &str, start: &str) -> bool {
    flight
        .match_indices(start)
        .any(|(at, _)| !flight[..at].ends_with('\\'))
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let from = entry?.path();
        let Some(name) = from.file_name() else {
            continue;
        };
        let to = to.join(name);
        // Also through a link, such as `public/storage`.
        if from.is_dir() {
            fs::create_dir_all(&to)?;
            copy(&from, &to)?;
        } else if from.exists() {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
