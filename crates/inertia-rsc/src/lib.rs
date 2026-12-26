//! React server components written in Rust, inside Inertia pages.
//!
//! Write markup in an `.rsx` file, render it in a handler with [`Rsc`], and
//! pass the result to an Inertia page as an ordinary prop. The page shows it
//! with `<Rsc content={...} />` from the `inertia-rsc` npm package.
//!
//! ```ignore
//! inertia_rsc::rsx_mod!(pages); // resources/rsx/pages.rsx
//!
//! async fn venues(rsc: Rsc) -> laravel::Result<Page> {
//!     let content = rsc.render(pages::venues_page()).await?;
//!     Ok(inertia::render("Venues", props! { content => content }))
//! }
//! ```
pub use rust_rsc;
pub use rust_rsc::Node;

mod content;
mod middleware;
mod render;
mod stream;

pub use content::ServerContent;
pub use middleware::RscMiddleware;
pub use render::{RenderFailed, Rsc};

use rust_rsc::IntoNode;

/// The middleware [`Rsc`] needs. Append it before Inertia's:
/// `web.append(inertia_rsc::middleware!());`
///
/// A macro, because it reads the build id that the app's own build script made.
#[macro_export]
macro_rules! middleware {
    () => {
        $crate::RscMiddleware::new(env!("INERTIA_RSC_BUILD"))
    };
}

/// Include a compiled `.rsx` file: `rsx_mod!(pub pages);` loads `pages.rsx`
/// from the folder given to the compiler in `build.rs`.
#[macro_export]
macro_rules! rsx_mod {
    ($vis:vis $name:ident) => {
        #[allow(non_snake_case, unused_parens, unused_braces)]
        $vis mod $name {
            include!(concat!(env!("OUT_DIR"), "/", stringify!($name), ".rs"));
        }
    };
}

/// Turns a `{...}` child into a node: a single node/string/number/Option,
/// or anything iterable (which becomes a keyed list).
#[doc(hidden)]
#[macro_export]
macro_rules! child {
    ($e:expr) => {{
        #[allow(unused_imports)]
        use $crate::{ViaIter as _, ViaNode as _};
        (&mut $crate::Slot(Some($e))).rsx_node()
    }};
}

#[doc(hidden)]
pub struct Slot<T>(pub Option<T>);

// Method lookup tries `ViaNode` first and only falls back to `ViaIter`, which
// is how one `{...}` syntax can accept both nodes and iterators.
#[doc(hidden)]
pub trait ViaNode {
    fn rsx_node(&mut self) -> Node;
}
impl<T: IntoNode> ViaNode for Slot<T> {
    fn rsx_node(&mut self) -> Node {
        self.0.take().expect("used once").into_node()
    }
}

#[doc(hidden)]
pub trait ViaIter {
    fn rsx_node(&mut self) -> Node;
}
impl<T> ViaIter for &mut Slot<T>
where
    T: IntoIterator,
    T::Item: IntoNode,
{
    fn rsx_node(&mut self) -> Node {
        rust_rsc::list(self.0.take().expect("used once"))
    }
}
