//! Pages as files, for a host without a server: `output: 'export'` in Next.js.
use std::fs;
use std::path::{Component, Path, PathBuf};

use laravel::axum::http::header::CONTENT_TYPE;
use laravel::axum::http::StatusCode;
use laravel::{Application, Result};
use serde_json::Value as Json;

use crate::files::decoded;
use crate::node;
use crate::render::FIRST_FUNCTION;
use crate::stored::{addresses, Site};

/// Writes the pages of `#[stored_page]` into `folder`, which must be new or empty, with the files of `public`. Any host
/// that gives files can then show the site. Returns the addresses of the pages.
///
/// It writes the pages that [`store_pages`](crate::store_pages) makes: those whose route has no parameters, and those that
/// `#[stored_page(paths = …)]` names. `/films/1` becomes `films/1.html`, as in Next.js, and `films/1.json` for a visit by a
/// link. `others` are more addresses, such as `/sitemap.xml`. The page that the app has for an address that does not exist
/// becomes `404.html`.
///
/// Build the scripts first, and let Inertia's Node process run. Links start at the root of the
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
/// action, more rows of a [`LongList`](crate::LongList), or an `<Image>` that the app makes smaller. Also when a route with
/// parameters does not name its pages with `paths`, when a page fails, has no server content or got no HTML because Node does not run or could not make it, and
/// when a file cannot be written. With `INERTIA_SSR=false` or `without_ssr()` the pages have no HTML, and an `<Image>` is not noticed.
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
    // Links can lead there too.
    let named = std::path::absolute(folder)?;
    let real = named
        .ancestors()
        .find_map(|above| above.canonicalize().ok());
    let mut above = named
        .ancestors()
        .chain(real.iter().flat_map(|real| real.ancestors()));
    let real_public = public.canonicalize().ok();
    if above.any(|folder| folder == public || Some(folder) == real_public.as_deref()) {
        return Err(laravel::Error::msg(format!(
            "the folder {} is in `public`, which is copied into it. Choose another place",
            folder.display()
        )));
    }
    if public.join("hot").exists() {
        return Err(laravel::Error::msg(
            "Vite's dev server runs, or did not end well (`public/hot` is there). Pages for a host need the built scripts",
        ));
    }
    // All of them first: without the last one, there is no site.
    let site = Site::of(app, true)?;
    let mut files = Vec::new();
    let (paths, unknown) = addresses(app).await?;
    if let Some(route) = unknown.first() {
        return Err(laravel::Error::msg(format!(
            "which pages does the route {route} have? Name them with `#[stored_page(paths = …)]`"
        )));
    }
    for path in &paths {
        let (page, visit) = site.page(path).await?;
        has_not_failed(path, &page.1)?;
        needs_no_app(path, &page.1, &visit.1)?;
        // One with `without_ssr()` has none on purpose.
        if app.config().inertia.ssr
            && node::lacks_html(&String::from_utf8_lossy(&page.1))
            && !app.scope(node::is_there).await
        {
            return Err(laravel::Error::msg(format!(
                "the page {path} was not written: Inertia's Node process does not answer, so it has no HTML. Build it with `npm run build:ssr` and start it with `npm run ssr`"
            )));
        }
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
        has_not_failed(path, &body)?;
        files.push((relative(path)?, body));
    }
    let (parts, body) = site.ask("/404", None).await?;
    let html = parts
        .headers
        .get(CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"text/html"));
    if parts.status == StatusCode::NOT_FOUND && html {
        has_not_failed("/404", &body)?;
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

/// Node says it in the page when it could not make the HTML. See `sayingWhatFailed` in server.tsx.
fn has_not_failed(path: &str, body: &[u8]) -> Result<()> {
    let body = String::from_utf8_lossy(body);
    let after = body.split_once("<!--rsc-failed:").map(|(_, after)| after);
    let Some((reason, _)) = after.and_then(|after| after.split_once("-->")) else {
        return Ok(());
    };
    let reason = decoded(reason).unwrap_or_else(|| reason.to_owned());
    Err(laravel::Error::msg(format!(
        "the page {path} was not written: Node could not make its HTML: {reason}. If the page only works in the browser, give it `without_ssr()`"
    )))
}

/// What a page asks of the app later.
fn needs_no_app(path: &str, html: &[u8], visit: &[u8]) -> Result<()> {
    // The browser learns from the content that the links on this page lead to files.
    if !String::from_utf8_lossy(visit).contains("\"as_file\":true") {
        return Err(laravel::Error::msg(format!(
            "the page {path} cannot be a file, because it has no server content: links on it would ask the app for pages"
        )));
    }
    let page: Json = serde_json::from_slice(visit)?;
    let props = page["props"].as_object().into_iter().flatten();
    let mut flights = props.filter_map(|(_, value)| value["flight"].as_str());
    let needs = if flights.any(|flight| has(flight, &format!("\"$h{FIRST_FUNCTION:x}\""))) {
        "an action"
    } else if String::from_utf8_lossy(html).contains("=\"/_image?") {
        // `<Image>` is a client component, so its addresses are only in the HTML. A `"` in a text is `&quot;` there. The
        // address is that of image.tsx.
        "an `<Image>` that this app makes smaller. Give it a `loader`, or use `<img>`"
    } else {
        return Ok(());
    };
    Err(laravel::Error::msg(format!(
        "the page {path} cannot be a file, because it has {needs}"
    )))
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

#[cfg(test)]
mod tests {
    use super::needs_no_app;

    #[test]
    fn a_picture_that_the_app_makes_is_found_in_the_html() {
        let visit = br#"{"props":{"content":{"flight":"","as_file":true}}}"#;
        let html = br#"<img srcSet="/_image?url=%2Fa.jpg&amp;w=640&amp;q=75 1x"/>"#;
        let error = needs_no_app("/a", html, visit).unwrap_err().to_string();
        assert!(error.contains("`<Image>`"), "{error}");
        let text = br#"<code>src=&quot;/_image?url=a&quot;</code>"#;
        needs_no_app("/a", text, visit).unwrap();
    }
}
