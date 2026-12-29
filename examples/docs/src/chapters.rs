//! What `build.rs` made of the texts.
use inertia_rsc::Node;

pub struct Chapter {
    pub slug: &'static str,
    pub title: &'static str,
    /// A guide from `docs`, and not a chapter of the README.
    pub guide: bool,
    /// Is it a large one, its id, and its text.
    pub headings: &'static [(bool, &'static str, &'static str)],
    /// The id of a heading, its text, and the words under it.
    pub sections: &'static [(&'static str, &'static str, &'static str)],
    pub content: fn() -> Node,
}

impl Chapter {
    pub fn address(&self) -> String {
        format!("/{}", self.slug)
    }
}

include!(concat!(env!("OUT_DIR"), "/chapters.rs"));
