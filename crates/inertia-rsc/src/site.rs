//! Files that search engines and browsers ask for: `sitemap.xml`, `robots.txt` and
//! `manifest.webmanifest`. In Next.js they are files in the `app` folder. Here they are what a
//! route returns.
use std::fmt::{Display, Write};

use laravel::axum::http::header;
use laravel::http::{IntoResponse, Response};
use serde::Serialize;

/// What a route for `/sitemap.xml` returns:
///
/// ```
/// use inertia_rsc::{Sitemap, SitemapUrl};
///
/// async fn sitemap() -> Sitemap {
///     Sitemap::new()
///         .url("/")
///         .url(SitemapUrl::new("/photos/1").last_modified("2026-12-28").priority(0.8))
/// }
/// ```
///
/// An address without a host gets that of the app. A file has at most 50 000 addresses: make
/// several, and list them in a [`SitemapIndex`].
#[derive(Debug, Clone, Default)]
pub struct Sitemap {
    urls: Vec<SitemapUrl>,
}

impl Sitemap {
    pub fn new() -> Self {
        Self::default()
    }
    #[must_use]
    pub fn url(mut self, url: impl Into<SitemapUrl>) -> Self {
        self.urls.push(url.into());
        self
    }
    #[must_use]
    pub fn urls<U: Into<SitemapUrl>>(mut self, urls: impl IntoIterator<Item = U>) -> Self {
        self.urls.extend(urls.into_iter().map(Into::into));
        self
    }

    fn xml(&self, absolute: impl Fn(&str) -> String) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\" xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\">\n");
        for url in &self.urls {
            let _ = write!(out, "<url><loc>{}</loc>", Escaped(&absolute(&url.url)));
            for (language, other) in &url.alternates {
                let (language, other) = (Escaped(language), absolute(other));
                let _ = write!(
                    out,
                    "<xhtml:link rel=\"alternate\" hreflang=\"{language}\" href=\"{}\"/>",
                    Escaped(&other)
                );
            }
            for image in &url.images {
                let _ = write!(
                    out,
                    "<image:image><image:loc>{}</image:loc></image:image>",
                    Escaped(&absolute(image))
                );
            }
            if let Some(time) = &url.last_modified {
                let _ = write!(out, "<lastmod>{}</lastmod>", Escaped(time));
            }
            if let Some(how_often) = url.changes {
                let _ = write!(out, "<changefreq>{how_often}</changefreq>");
            }
            if let Some(priority) = url.priority {
                let _ = write!(out, "<priority>{priority}</priority>");
            }
            out.push_str("</url>\n");
        }
        out + "</urlset>\n"
    }
}

/// One address of a [`Sitemap`].
#[derive(Debug, Clone, Default)]
pub struct SitemapUrl {
    url: String,
    last_modified: Option<String>,
    changes: Option<&'static str>,
    priority: Option<f32>,
    alternates: Vec<(String, String)>,
    images: Vec<String>,
}

impl<T: Into<String>> From<T> for SitemapUrl {
    fn from(url: T) -> Self {
        Self::new(url)
    }
}

impl SitemapUrl {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }
    /// A date, such as `2026-12-28`, or one of Laravel's times.
    #[must_use]
    pub fn last_modified(mut self, time: impl Display) -> Self {
        let time = time.to_string();
        // `2026-12-28T10:00:00+01:00[Europe/Brussels]`
        let end = time.find('[').unwrap_or(time.len());
        self.last_modified = Some(time[..end].to_owned());
        self
    }
    /// How often it changes: `always`, `hourly`, `daily`, `weekly`, `monthly`, `yearly` or `never`.
    #[must_use]
    pub fn changes(mut self, how_often: &'static str) -> Self {
        self.changes = Some(how_often);
        self
    }
    /// From 0 to 1, next to the other addresses of this site.
    #[must_use]
    pub fn priority(mut self, priority: f32) -> Self {
        self.priority = Some(priority.clamp(0.0, 1.0));
        self
    }
    /// The same page in another language.
    #[must_use]
    pub fn alternate(mut self, language: impl Into<String>, url: impl Into<String>) -> Self {
        self.alternates.push((language.into(), url.into()));
        self
    }
    /// A picture on the page.
    #[must_use]
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.images.push(url.into());
        self
    }
}

/// A list of [`Sitemap`]s, like `generateSitemaps` in Next.js.
#[derive(Debug, Clone, Default)]
pub struct SitemapIndex {
    urls: Vec<String>,
}

impl SitemapIndex {
    /// The addresses of the sitemaps: `SitemapIndex::new((0..3).map(|n| format!("/sitemap/{n}.xml")))`.
    pub fn new<U: Into<String>>(urls: impl IntoIterator<Item = U>) -> Self {
        Self {
            urls: urls.into_iter().map(Into::into).collect(),
        }
    }

    fn xml(&self, absolute: impl Fn(&str) -> String) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
        for url in &self.urls {
            let _ = writeln!(
                out,
                "<sitemap><loc>{}</loc></sitemap>",
                Escaped(&absolute(url))
            );
        }
        out + "</sitemapindex>\n"
    }
}

/// What a route for `/robots.txt` returns:
///
/// ```
/// use inertia_rsc::RobotsTxt;
///
/// async fn robots() -> RobotsTxt {
///     RobotsTxt::new().disallow("*", "/admin").sitemap("/sitemap.xml")
/// }
/// ```
///
/// Without any rule everything is allowed. It asks and does not protect: anyone can still
/// open the pages.
#[derive(Debug, Clone, Default)]
pub struct RobotsTxt {
    /// By the name of the robot, in the order in which they were added.
    rules: Vec<(String, Vec<String>)>,
    sitemaps: Vec<String>,
}

impl RobotsTxt {
    pub fn new() -> Self {
        Self::default()
    }
    /// `robot` is its name, or `*` for all that have no rules of their own.
    #[must_use]
    pub fn allow(self, robot: &str, path: &str) -> Self {
        self.rule(robot, "Allow", path)
    }
    #[must_use]
    pub fn disallow(self, robot: &str, path: &str) -> Self {
        self.rule(robot, "Disallow", path)
    }
    /// Seconds between two visits. Not every robot knows this.
    #[must_use]
    pub fn crawl_delay(self, robot: &str, seconds: u32) -> Self {
        self.rule(robot, "Crawl-delay", &seconds.to_string())
    }
    #[must_use]
    pub fn sitemap(mut self, url: impl Into<String>) -> Self {
        self.sitemaps.push(url.into());
        self
    }

    fn rule(mut self, robot: &str, what: &str, value: &str) -> Self {
        // A line break would start a rule of its own.
        let line = format!("{what}: {value}").replace(['\r', '\n'], "");
        match self.rules.iter_mut().find(|(name, _)| name == robot) {
            Some((_, lines)) => lines.push(line),
            None => self
                .rules
                .push((robot.replace(['\r', '\n'], ""), vec![line])),
        }
        self
    }

    fn text(&self, absolute: impl Fn(&str) -> String) -> String {
        let mut out = String::new();
        for (robot, lines) in &self.rules {
            let _ = writeln!(out, "User-Agent: {robot}\n{}\n", lines.join("\n"));
        }
        if self.rules.is_empty() {
            out.push_str("User-Agent: *\nAllow: /\n\n");
        }
        for url in &self.sitemaps {
            let _ = writeln!(out, "Sitemap: {}", absolute(url).replace(['\r', '\n'], ""));
        }
        out
    }
}

/// What a route for `/manifest.webmanifest` returns, with which a site can be installed:
/// `WebManifest(json!({"name": "Photos", "start_url": "/", "display": "standalone"}))`.
#[derive(Debug, Clone)]
pub struct WebManifest<T>(pub T);

pub(crate) struct Escaped<'a>(pub(crate) &'a str);
impl Display for Escaped<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for letter in self.0.chars() {
            match letter {
                '&' => f.write_str("&amp;")?,
                '<' => f.write_str("&lt;")?,
                '>' => f.write_str("&gt;")?,
                '"' => f.write_str("&quot;")?,
                other => f.write_char(other)?,
            }
        }
        Ok(())
    }
}

fn absolute(url: &str) -> String {
    if url.contains("://") {
        return url.to_owned();
    }
    laravel::url::to(url)
}

impl IntoResponse for Sitemap {
    fn into_response(self) -> Response {
        (
            [(header::CONTENT_TYPE, "application/xml")],
            self.xml(absolute),
        )
            .into_response()
    }
}
impl IntoResponse for SitemapIndex {
    fn into_response(self) -> Response {
        (
            [(header::CONTENT_TYPE, "application/xml")],
            self.xml(absolute),
        )
            .into_response()
    }
}
impl IntoResponse for RobotsTxt {
    fn into_response(self) -> Response {
        (
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            self.text(absolute),
        )
            .into_response()
    }
}
impl<T: Serialize> IntoResponse for WebManifest<T> {
    fn into_response(self) -> Response {
        let mut response = laravel::axum::Json(self.0).into_response();
        let kind = header::HeaderValue::from_static("application/manifest+json");
        response.headers_mut().insert(header::CONTENT_TYPE, kind);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here(url: &str) -> String {
        format!("https://a.be{url}")
    }

    #[test]
    fn a_sitemap() {
        let url = SitemapUrl::new("/?a=1&b=<2>")
            .last_modified("2026-12-28T10:00:00+01:00[Europe/Brussels]")
            .changes("daily")
            .priority(2.0)
            .alternate("nl", "/nl");
        let xml = Sitemap::new().url(url).url("/about").xml(here);
        assert!(xml.contains("<url><loc>https://a.be/?a=1&amp;b=&lt;2&gt;</loc><xhtml:link rel=\"alternate\" hreflang=\"nl\" href=\"https://a.be/nl\"/><lastmod>2026-12-28T10:00:00+01:00</lastmod><changefreq>daily</changefreq><priority>1</priority></url>\n<url><loc>https://a.be/about</loc></url>"), "{xml}");
        let index = SitemapIndex::new(["/sitemap/0.xml"]).xml(here);
        assert!(
            index.contains("<sitemap><loc>https://a.be/sitemap/0.xml</loc></sitemap>"),
            "{index}"
        );
    }

    #[test]
    fn robots() {
        let robots = RobotsTxt::new()
            .disallow("*", "/admin")
            .disallow("BadBot", "/")
            .allow("*", "/admin/help\nUser-Agent: x")
            .sitemap("/sitemap.xml");
        assert_eq!(robots.text(here), "User-Agent: *\nDisallow: /admin\nAllow: /admin/helpUser-Agent: x\n\nUser-Agent: BadBot\nDisallow: /\n\nSitemap: https://a.be/sitemap.xml\n");
        assert_eq!(RobotsTxt::new().text(here), "User-Agent: *\nAllow: /\n\n");
    }
}
