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
    /// React's description of the content, exactly as rust-rsc wrote it.
    pub(crate) flight: String,
}

impl ServerContent {
    /// React's description of the content (the Flight format).
    pub fn flight(&self) -> &str {
        &self.flight
    }
}
