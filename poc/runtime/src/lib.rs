//! Small runtime used by the Rust code that `rust-rsc-jsx-compiler` generates.
pub use rust_rsc;

use rust_rsc::{IntoNode, Node};

/// Include a compiled `.rsx` file: `rsx_mod!(pub pages);` loads `app/pages.rsx`.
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
