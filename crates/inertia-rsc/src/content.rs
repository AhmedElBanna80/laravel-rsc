use std::collections::BTreeMap;

use serde::Serialize;

/// Rendered server content: the value of an Inertia prop that the page shows
/// with `<Rsc>`. It must be a top-level prop of the page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ServerContent {
    /// Marks the value as server content. The number is the format version.
    #[serde(rename = "$rsc")]
    pub(crate) version: u8,
    /// Which set of client components the Rust binary was built with.
    pub(crate) build: &'static str,
    /// Written for React's development build.
    pub(crate) dev: bool,
    /// The request this content answers: path and query.
    pub(crate) url: String,
    /// What the route names in the address, such as `film` in `/films/{film}`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) params: BTreeMap<String, String>,
    /// React's description of the content, exactly as rust-rsc wrote it: all
    /// of it, or the first piece.
    pub(crate) flight: String,
    /// There is more to come, and this is the number it carries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) open: Option<u32>,
    /// What is still to come never will: this page was only fetched in advance.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) shell: bool,
    /// It is the same for everyone. If it is a `shell` too, the page of this visitor, which
    /// has the rest, is to be asked for.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) stored: bool,
    /// Different in each response, when there is more to come. Inertia keeps
    /// the old prop when the new one is equal, and the browser would then not
    /// ask for the slow parts, which may have changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
    /// Only while Vite's dev server runs: why nobody saw this page at once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) waited: Option<Waited>,
    /// The app has pages that a CDN may keep, so visits have an address of their own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) cdn: bool,
    /// The page is a file, and so are the answers to visits.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) as_file: bool,
    /// With `as_file`, when the site is not at the root of its host: the path that it has there, such as `/project`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) files_under: Option<String>,
    /// What Node writes where the CSP nonce goes in a script of the app. Another one in each
    /// response, or text of a visitor could become the nonce.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) nonce: Option<String>,
}

/// What a page has waited for before anything of it could be shown.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct Waited {
    pub(crate) ms: u64,
    pub(crate) parts: Vec<String>,
}
