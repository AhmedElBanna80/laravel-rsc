//! Pages as files, for a host without a server: `output: 'export'` in Next.js.
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use laravel::axum::http::header::CONTENT_TYPE;
use laravel::axum::http::StatusCode;
use laravel::{Application, Result};
use serde_json::Value as Json;

use crate::files::decoded;
use crate::node;
use crate::render::FIRST_FUNCTION;
use crate::site::Escaped;
use crate::stored::{addresses, Site};

/// Writes the pages of `#[stored_page]` into `folder`, which must be new or empty, with the files of `public`. Any host
/// that gives files can then show the site. Returns the addresses of the pages.
///
/// It writes the pages that [`store_pages`](crate::store_pages) makes: those whose route has no parameters, and those that
/// `#[stored_page(paths = …)]` names. `/films/1` becomes `films/1.html`, as in Next.js, and `films/1.json` for a visit by a
/// link. `others` are more addresses, such as `/sitemap.xml`. The page that the app has for an address that does not exist
/// becomes `404.html`.
///
/// Build the scripts first, and let Inertia's Node process run. The site is for the root of its host. For one at
/// `https://example.com/docs/` there is [`export_pages_under`].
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
/// when a file cannot be written: an address in `others` cannot end in `/`, nor can one be a file and have another below it,
/// such as `/feed` and `/feed/atom.xml`. What fails inside a `<Suspense>` leaves its fallback, and is only in the log of Node. With `INERTIA_SSR=false` or `without_ssr()` the pages have no HTML, and an `<Image>` is not noticed.
pub async fn export_pages(
    app: &Application,
    folder: impl AsRef<Path>,
    others: &[&str],
) -> Result<Vec<String>> {
    export(app, "", folder.as_ref(), others).await
}

/// [`export_pages`] for a host that has the site at a path, such as `https://name.example/project/`: `basePath` in Next.js.
///
/// The app has its routes at this path too, in a group with that prefix, and its links and the addresses in `others`
/// start with it. The files do not: `/project/films/1` becomes `films/1.html`, and the host puts the folder at `/project/`.
///
/// Set `ASSET_URL` to the path, both when you build the scripts and here. What is in `public` is at the path as well, so a
/// picture is `/project/logo.svg`. An `ASSET_URL` on another host, a CDN, is fine too.
///
/// ```ignore
/// inertia_rsc::export_pages_under(&app, "/project", "dist", &["/project/sitemap.xml"]).await?;
/// ```
///
/// # Errors
///
/// As [`export_pages`]. Also when a page is not at this path, or `ASSET_URL` leads to another one on the same host.
pub async fn export_pages_under(
    app: &Application,
    path: &str,
    folder: impl AsRef<Path>,
    others: &[&str],
) -> Result<Vec<String>> {
    let path = path.trim_matches('/');
    let under = if path.is_empty() {
        String::new()
    } else {
        format!("/{path}")
    };
    export(app, &under, folder.as_ref(), others).await
}

/// `under`: empty, or like `/project`.
async fn export(
    app: &Application,
    under: &str,
    folder: &Path,
    others: &[&str],
) -> Result<Vec<String>> {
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
    let settings = &app.config().app;
    let assets = settings.asset_url.as_deref().unwrap_or_default();
    if !under.is_empty() && !has_scripts(under, assets, &settings.url) {
        return Err(laravel::Error::msg(format!(
            "the scripts of a site at {under} are there too. Set ASSET_URL={under}, also when you build them"
        )));
    }
    // All of them first: without the last one, there is no site.
    let site = Site::of(app, Some(under))?;
    let mut files = Vec::new();
    let (paths, unknown) = addresses(app).await?;
    if let Some(route) = unknown.first() {
        return Err(laravel::Error::msg(format!(
            "which pages does the route {route} have? Name them with `#[stored_page(paths = …)]`"
        )));
    }
    for path in &paths {
        let name = inside(under, path)?;
        let (html, json) = (file_of(name, "html", path)?, file_of(name, "json", path)?);
        let (page, visit) = site.page(path).await?;
        needs_no_app(path, &page.1, &visit.1)?;
        // Without a bundle Inertia does not even ask Node. One with `without_ssr()` has none on purpose.
        if app.config().inertia.ssr
            && node::lacks_html(&String::from_utf8_lossy(&page.1))
            && !app.scope(node::is_there).await
        {
            return Err(site.lacks_html(path, None).await);
        }
        files.push((html, page.1));
        files.push((json, visit.1));
    }
    for path in others {
        let name = inside(under, path)?;
        let (parts, body) = site.ask(path, None).await?;
        if parts.status != StatusCode::OK {
            let status = parts.status;
            return Err(laravel::Error::msg(format!(
                "{path} was not written: it has status {status}"
            )));
        }
        files.push((relative(name, path)?, body));
    }
    let (parts, body) = site.ask(&format!("{under}/404"), None).await?;
    let html = parts
        .headers
        .get(CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"text/html"));
    if parts.status == StatusCode::NOT_FOUND && html {
        files.push((PathBuf::from("404.html"), knows_files(under, &body).into()));
    }

    let names: Vec<&Path> = files.iter().map(|(file, _)| file.as_path()).collect();
    if let Some(name) = file_and_folder(&names, &public) {
        return Err(laravel::Error::msg(format!(
            "{} would be a file and a folder. An address, or a file in `public`, has this name, and another is below it",
            name.display()
        )));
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

/// A name that one of `files` has and that is a folder for another. What is in `public` counts too.
fn file_and_folder<'a>(files: &[&'a Path], public: &Path) -> Option<&'a Path> {
    let all: HashSet<&Path> = files.iter().copied().collect();
    files.iter().find_map(|file| {
        let mut folders = file.ancestors().skip(1);
        folders
            .find(|folder| all.contains(folder) || public.join(folder).is_file())
            .or_else(|| public.join(file).is_dir().then_some(*file))
    })
}

/// Does `ASSET_URL` lead to the site at `under`, or to another host, such as a CDN?
fn has_scripts(under: &str, assets: &str, app: &str) -> bool {
    // `https://name.example/project` is the host `name.example` and the path `/project`.
    let parts = |url: &str| -> Option<(String, String)> {
        let rest = url.split_once("//")?.1;
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        Some((host.to_lowercase(), path.to_owned()))
    };
    let path = match parts(assets) {
        Some((host, _)) if parts(app).is_none_or(|(own, _)| own != host) => return true,
        Some((_, path)) => path,
        None => assets.to_owned(),
    };
    let path = path.trim_end_matches('/');
    decoded(path).as_deref().unwrap_or(path) == under
}

/// The page for what is not there can be one without server content, which would tell the browser that links lead to
/// files. `mount.tsx` reads this.
fn knows_files(under: &str, html: &[u8]) -> Vec<u8> {
    let html = String::from_utf8_lossy(html);
    let mark = format!(
        "<meta name=\"inertia-rsc-files\" content=\"{}\">",
        Escaped(under)
    );
    // HTML does not need the tag `</head>`. The script looks in the whole document.
    let at = html.find("</head>").unwrap_or(html.len());
    format!("{}{mark}{}", &html[..at], &html[at..]).into_bytes()
}

/// The address without the path of the site, which the host adds.
fn inside<'a>(under: &str, path: &'a str) -> Result<&'a str> {
    let address = path.trim_start_matches('/');
    let rest = if under.is_empty() {
        Some(address)
    } else {
        let rest = address.strip_prefix(&under[1..]);
        rest.filter(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    rest.ok_or_else(|| {
        laravel::Error::msg(format!(
            "the address {path} is not in {under}, where the host has this site. Put its route in a group with that prefix"
        ))
    })
}

/// `/films/1` is in the file `films/1.html`. A host decodes the address before it looks for the file.
fn file_of(path: &str, kind: &str, address: &str) -> Result<PathBuf> {
    let path = path.trim_matches('/');
    let path = if path.is_empty() { "index" } else { path };
    relative(&format!("{path}.{kind}"), address)
}

/// `address`: as the app has it, for the error.
fn relative(path: &str, address: &str) -> Result<PathBuf> {
    let name = decoded(path.trim_start_matches('/'));
    // A `Path` leaves out a `/` or `/.` at the end, and writing the file would fail.
    let name =
        name.filter(|name| !name.ends_with('/') && !name.ends_with("/.") && !name.contains('\0'));
    name.map(PathBuf::from)
        .filter(|file| {
            file.file_name().is_some()
                && file
                    .components()
                    .all(|part| matches!(part, Component::Normal(_)))
        })
        .ok_or_else(|| {
            laravel::Error::msg(format!(
                "the address {address} cannot be the name of a file"
            ))
        })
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
    use super::{file_and_folder, has_scripts, knows_files, needs_no_app, relative};
    use std::path::Path;

    #[test]
    fn what_can_be_the_name_of_a_file() {
        assert_eq!(
            relative("/a/b%20c.txt", "").unwrap().to_str(),
            Some("a/b c.txt")
        );
        for address in [
            "/", "/a/", "/a%2F", "/a/.", "/a/%2E", "/a/../b", "/..", "/a%00",
        ] {
            let error = relative(address, address).unwrap_err().to_string();
            assert!(
                error.contains(&format!("the address {address} cannot")),
                "{error}"
            );
        }
    }

    #[test]
    fn a_file_is_no_folder() {
        let public = Path::new(env!("CARGO_MANIFEST_DIR"));
        let clash = |files: &[&'static str]| {
            let files: Vec<&Path> = files.iter().map(Path::new).collect();
            file_and_folder(&files, public).map(|file| file.display().to_string())
        };
        assert_eq!(
            clash(&["feed.html", "feed/atom.xml", "a/b/c"]).as_deref(),
            None
        );
        assert_eq!(clash(&["feed", "feed/atom.xml"]).as_deref(), Some("feed"));
        assert_eq!(clash(&["a/b/c", "a"]).as_deref(), Some("a"));
        assert_eq!(clash(&["Cargo.toml/a.html"]).as_deref(), Some("Cargo.toml"));
        assert_eq!(clash(&["src"]).as_deref(), Some("src"));
    }

    #[test]
    fn a_page_for_what_is_not_there_has_the_mark_without_a_head_too() {
        let mark = "<meta name=\"inertia-rsc-files\" content=\"/a\">";
        let with = |html: &str| String::from_utf8(knows_files("/a", html.as_bytes())).unwrap();
        assert_eq!(with("<head></head><p>"), format!("<head>{mark}</head><p>"));
        assert_eq!(
            with("<title>Lost</title><p>"),
            format!("<title>Lost</title><p>{mark}")
        );
    }

    #[test]
    fn where_the_scripts_are() {
        let fits = |assets| has_scripts("/my café", assets, "https://name.test/my%20café");
        for assets in [
            "/my café",
            "/my%20caf%C3%A9/",
            "https://name.test/my%20café",
            "https://cdn.test",
            "//cdn.test/a",
        ] {
            assert!(fits(assets), "{assets}");
        }
        for assets in [
            "",
            "/",
            "my café",
            "/my",
            "https://name.test",
            "https://NAME.test/other",
            "//name.test/other",
        ] {
            assert!(!fits(assets), "{assets}");
        }
    }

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
