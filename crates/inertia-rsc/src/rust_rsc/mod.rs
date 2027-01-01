//! The part of [rust-rsc](https://github.com/jnsdnnls/rust-rsc) that this crate uses:
//! node trees, and the writer of React's Flight format. Copied from commit `fe9ec90`,
//! version 0.1.0. It belongs to its authors, under MIT OR Apache-2.0: see `LICENSE-MIT` and
//! `LICENSE-APACHE` in this folder.
//!
//! Changed here: only what this crate uses was copied, so not the HTML renderer; `Node`
//! can get more variants, and has one for cached components and one for promises, which are new; an error keeps Laravel's own; `Props::with_all`, `from_entries` and `iter` are new. Names and
//! texts that are fixed in the markup are not copied (`known`), and a text is written without a copy. Inside
//! a `<Suspense>` of the app, a client component has no empty boundary of its own. `timed` and `on_client` of
//! `RenderOptions` are new, and each lazy part runs in `crate::stored::part`. The rest of the
//! output is the same, which `examples/venues/src/tests` compares with the original.
#![forbid(unsafe_code)]

mod flight;
pub(crate) mod node;
mod render;
mod value;

#[doc(hidden)]
pub use node::known;
pub use node::{
    client, client_export, client_with_children, el, fragment, lazy, list, suspense, text,
    ClientReference, Element, ElementType, IntoChildren, IntoNode, IntoRenderResult, Node,
    RenderError, SuspenseNode,
};
pub(crate) use node::{failure, Lazy, LazyFuture, LazyState};
pub(crate) use render::panic_message;
pub use render::{
    render, render_to_string, render_to_string_with, render_with, RenderOptions, RscStream,
};
pub use value::{IntoProps, Props, Value};
