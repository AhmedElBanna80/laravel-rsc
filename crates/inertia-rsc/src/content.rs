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
    /// React's description of the content, exactly as rust-rsc wrote it: all
    /// of it, or the first piece.
    pub(crate) flight: String,
    /// There is more to come, and this is the number it carries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) open: Option<u32>,
    /// Different in each response, when there is more to come. Inertia keeps
    /// the old prop when the new one is equal, and the browser would then not
    /// ask for the slow parts, which may have changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
}

impl ServerContent {
    /// React's description of the content (the Flight format). Slow parts may
    /// be missing: see [`Rsc::render`](crate::Rsc::render).
    pub fn flight(&self) -> &str {
        &self.flight
    }
}
