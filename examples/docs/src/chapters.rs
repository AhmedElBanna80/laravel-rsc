//! What `build.rs` made of the texts.
use std::sync::LazyLock;

use inertia_rsc::{Heading, Node};

pub struct Chapter {
    pub slug: &'static str,
    pub title: &'static str,
    /// A guide from `docs`, and not a chapter of the README.
    pub guide: bool,
    pub headings: &'static [Heading],
    /// The id of a heading, its text, and the words under it.
    pub sections: &'static [(&'static str, &'static str, &'static str)],
    pub content: fn() -> Node,
}

impl Chapter {
    pub fn address(&self) -> String {
        at(&format!("/{}", self.slug))
    }
}

/// An address of this site. A host may have the site at a path, such as `/laravel-rsc`, which is then in `SITE_PATH`.
pub fn at(address: &str) -> String {
    let whole = format!("{}{address}", site_path());
    match whole.trim_end_matches('/') {
        "" => whole,
        address => address.to_owned(),
    }
}

/// Empty, or like `/laravel-rsc`.
pub fn site_path() -> &'static str {
    static PATH: LazyLock<String> =
        LazyLock::new(|| std::env::var("SITE_PATH").unwrap_or_default());
    &PATH
}

include!(concat!(env!("OUT_DIR"), "/chapters.rs"));
