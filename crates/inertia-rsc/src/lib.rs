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
pub use rust_rsc::{Node, Props};

mod actions;
mod after;
mod cache;
mod call;
mod cdn;
mod consent;
mod content;
mod draft;
mod export;
mod files;
mod head;
#[cfg(feature = "images")]
mod images;
mod key;
mod links;
mod long_list;
mod middleware;
mod node;
mod node_failures;
#[cfg(feature = "og")]
mod og;
mod once;
mod page_query;
#[doc(hidden)]
pub mod props;
mod quick_markup;
mod render;
mod report;
#[doc(hidden)]
pub mod rust_rsc;
mod sealed;
#[doc(hidden)]
pub mod shapes;
mod site;
mod stored;
mod stream;
mod style;
mod tainted;
pub mod testing;
mod text_stream;
mod typescript;
mod use_cache;

#[doc(hidden)]
pub use actions::{action_state, action_types, run_action, ActionFn, Registered};
pub use actions::{redirect, Action, ActionContext, FieldErrors, FormData};
pub use after::after;
pub use cache::{cache_life, cache_tag, cached, revalidate_tag, update_tag, CacheLife};
pub use call::is_action;
#[doc(hidden)]
pub use call::{CheckCalls, FindCalls};
pub use cdn::on_expire;
pub use consent::Consent;
pub use content::ServerContent;
use content::Waited;
pub use draft::{draft_mode, DraftMode};
pub use export::{export_pages, export_pages_under};
#[cfg(feature = "images")]
pub use images::{picture, Images, Picture};
pub use inertia_rsc_macros::{
    action, once_per_request, page_query, stored_page, typescript, use_cache, CacheProps,
};
#[doc(hidden)]
pub use inventory;
#[doc(hidden)]
pub use links::{check_links, LinkTo};
pub use long_list::LongList;
#[doc(hidden)]
pub use middleware::set_crawlers;
#[doc(hidden)]
pub use middleware::RscMiddleware;
pub use middleware::CRAWLERS;
#[cfg(feature = "og")]
pub use og::ImageResponse;
#[doc(hidden)]
pub use once::OnceCall;
#[doc(hidden)]
pub use page_query::{empty_query, page_address, try_query, PageQuery};
#[doc(hidden)]
pub use quick_markup::{quick_list, quick_markup, Hole};
pub use render::{RenderFailed, Rsc};
pub use report::{on_request_error, ErrorKind, RequestError};
pub use sealed::Sealed;
pub use site::{RobotsTxt, Sitemap, SitemapIndex, SitemapUrl, WebManifest};
pub use stored::{connection, revalidate_path, store_pages, Connection};
#[doc(hidden)]
pub use stored::{stored_page as run_stored_page, StoredHandler, StoredPages};
pub use style::style;
pub use tainted::Tainted;
#[doc(hidden)]
pub use text_stream::Part as StreamedPart;
pub use text_stream::{text_stream, StreamedText};
#[doc(hidden)]
pub use use_cache::CacheCall;
pub use use_cache::CacheProps;

#[doc(hidden)]
pub use laravel::http::middleware::PreventRequestForgery;
#[doc(hidden)]
pub use laravel::inertia::middleware as inertia_middleware;
pub use node::node_at;
#[doc(hidden)]
pub use serde;
#[doc(hidden)]
pub use ts_rs;
#[doc(hidden)]
pub use typescript::{check_typescript, Types};

use std::future::Future;

use rust_rsc::{IntoNode, IntoRenderResult, RenderError};

/// Adds what [`Rsc`] and actions need to the app's middleware, and Inertia's own
/// middleware after it. An action runs at this point, so **call it after you add `web`
/// middleware of your own**, or that middleware does not guard actions:
///
/// ```ignore
/// .with_middleware(|middleware, _| {
///     middleware.web(|web| {
///         web.append(RequireActiveAccount);
///     });
///     inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
/// })
/// ```
///
/// Middleware sees a call as a `GET` of the page; [`is_action`] tells them apart.
///
/// If you changed Laravel's check for forged requests, give the same one here:
/// `forgery = PreventRequestForgery::new().origin_only()`. Leave out `except`: an exception for a
/// path would hold for a call of any action that is sent to a page there. Without `inertia`, add
/// `inertia::middleware(...)` after this yourself.
///
/// Crawlers get the whole page at once, because they may not run the scripts that put slow parts
/// in place. They are known by a word in their `User-Agent`. `crawlers = ["googlebot", "examplebot"]`
/// takes the place of the list in [`CRAWLERS`], like `htmlLimitedBots` in Next.js. To add one:
/// `crawlers = inertia_rsc::CRAWLERS.into_iter().chain(["feedfetcher"])`.
///
/// A macro, because it reads the build id that the app's own build script made.
#[macro_export]
macro_rules! install {
    (@ $middleware:expr, [$($inertia:expr)?] [$($forgery:expr)?] [$($crawlers:expr)?]) => {{
        $($crate::set_crawlers($crawlers);)?
        let middleware = &mut *$middleware;
        middleware.append($crate::FindCalls);
        middleware.web(|web| {
            web.prepend($crate::StoredPages);
            #[allow(unused_variables)]
            let forgery = $crate::PreventRequestForgery::new();
            $(let forgery = $forgery;)?
            web.append($crate::CheckCalls(forgery));
            web.append($crate::RscMiddleware::new(
                env!("INERTIA_RSC_BUILD"),
                env!("CARGO_MANIFEST_DIR"),
            ));
            $(web.append($crate::inertia_middleware($inertia));)?
        });
    }};
    (@ $middleware:expr, [] [$($forgery:expr)?] [$($crawlers:expr)?] inertia = $value:expr $(, $($rest:tt)*)?) => {
        $crate::install!(@ $middleware, [$value] [$($forgery)?] [$($crawlers)?] $($($rest)*)?)
    };
    (@ $middleware:expr, [$($inertia:expr)?] [] [$($crawlers:expr)?] forgery = $value:expr $(, $($rest:tt)*)?) => {
        $crate::install!(@ $middleware, [$($inertia)?] [$value] [$($crawlers)?] $($($rest)*)?)
    };
    (@ $middleware:expr, [$($inertia:expr)?] [$($forgery:expr)?] [] crawlers = $value:expr $(, $($rest:tt)*)?) => {
        $crate::install!(@ $middleware, [$($inertia)?] [$($forgery)?] [$value] $($($rest)*)?)
    };
    (@ $($other:tt)*) => {
        compile_error!("the options of `install!` are `inertia = ...`, `forgery = ...` and `crawlers = ...`, each at most once")
    };
    ($middleware:expr $(, $($options:tt)*)?) => {
        $crate::install!(@ $middleware, [] [] [] $($($options)*)?)
    };
}

/// For a test: is the committed TypeScript interface of the app's actions, in
/// `resources/js/server`, up to date? If not, the test writes it and fails, so
/// that you commit it. With the environment variable `CI` it only fails.
///
/// Put it in the crate that has the actions, in `src`. A test in `tests/` may not
/// see them.
///
/// ```ignore
/// #[test]
/// fn the_typescript_interface_is_up_to_date() {
///     inertia_rsc::check_typescript!();
/// }
/// ```
#[macro_export]
macro_rules! check_typescript {
    () => {
        $crate::check_typescript(env!("CARGO_MANIFEST_DIR"))
    };
}

/// For a test: does each `<Link>` in an `.rsx` file lead to a route of the app? It sees the addresses that are written in
/// the `href`, as a text or in a `format!`.
///
/// Put it in the crate that has the `.rsx` files, in `src`. A test in `tests/` sees no links, and fails when it sees none.
///
/// It also keeps `resources/js/server/app-routes.d.ts` up to date, as [`check_typescript!`] does with the actions. With that file,
/// TypeScript refuses other addresses in `<Link>` and `useRouter`, and `href` knows the types of each [`page_query`](macro@page_query). It fails
/// when the app lacks the route of one, or when a route has two.
///
/// ```ignore
/// #[laravel::test(app = crate::testing::create)]
/// async fn links_lead_somewhere(app: Application) {
///     inertia_rsc::check_links!(app);
/// }
/// ```
#[macro_export]
macro_rules! check_links {
    ($app:expr) => {
        $crate::check_links(&$app, env!("CARGO_MANIFEST_DIR"))
    };
}

/// A heading of an `.mdx` file: its module has them in `HEADINGS`, for a list of what is on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heading {
    /// 1 for `#`, 2 for `##`.
    pub level: u8,
    /// For a link: `#set-up`.
    pub id: &'static str,
    pub text: &'static str,
}

/// Include a compiled `.rsx` file from the folder given to the compiler in
/// `build.rs`: `rsx_mod!(pub pages);` loads `pages.rsx`. In a folder it works like
/// `use`: `rsx_mod!(venues::card);` makes `venues/card.rsx` the module `card`.
#[macro_export]
macro_rules! rsx_mod {
    (@ $vis:vis [$($folder:ident)*] $name:ident) => {
        #[allow(non_snake_case, unused_parens, unused_braces)]
        #[allow(clippy::redundant_field_names, clippy::match_single_binding)]
        #[allow(clippy::redundant_closure)] // Around the value of a promise.
        #[allow(clippy::clone_on_copy, clippy::needless_borrow, clippy::clone_on_ref_ptr)]
        $vis mod $name {
            include!(concat!(env!("OUT_DIR"), "/rsx", $("/", stringify!($folder),)* "/", stringify!($name), ".rs"));
        }
    };
    (@ $vis:vis [$($folder:ident)*] $next:ident :: $($rest:tt)+) => {
        $crate::rsx_mod!(@ $vis [$($folder)* $next] $($rest)+);
    };
    ($vis:vis $($path:ident)::+) => {
        $crate::rsx_mod!(@ $vis [] $($path)::+);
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

/// What a component returned: a node, or, from an async component, a future.
#[doc(hidden)]
#[macro_export]
macro_rules! component {
    ($e:expr) => {{
        #[allow(unused_imports)]
        use $crate::{ViaFuture as _, ViaNode as _};
        (&mut $crate::Slot(Some($e))).rsx_node()
    }};
}

/// The value of a `Promise` prop: a future of a `Result`, or of a plain value.
#[doc(hidden)]
#[macro_export]
macro_rules! later {
    ($e:expr) => {{
        #[allow(unused_imports)]
        use $crate::props::{ViaTry as _, ViaValue as _};
        (&mut $crate::Slot(Some($crate::props::later($e)))).rsx_promise()
    }};
}

/// A prop of a component whose file has a TypeScript error: any value compiles, so that the Rust that the file waits for can
/// be written. What is no value of a prop by itself is written as JSON, and a struct stops the page. `@borrowed` is
/// for a reference that the compiler of `.rsx` made.
#[doc(hidden)]
#[macro_export]
macro_rules! unchecked {
    ($component:literal, $prop:literal, @borrowed $e:expr) => {{
        #[allow(unused_imports)]
        use $crate::props::{ViaAnything as _, ViaClone as _, ViaSerialize as _};
        (&mut &mut &mut $crate::Slot(Some($e))).rsx_unchecked($component, $prop)
    }};
    ($component:literal, $prop:literal, $e:expr) => {{
        #[allow(unused_imports)]
        use $crate::props::{ViaAnything as _, ViaInto as _, ViaNodes as _, ViaSerialize as _};
        (&mut &mut &mut $crate::Slot(Some($e))).rsx_unchecked($component, $prop)
    }};
}

/// The only child of a `<Suspense>`: a `Result`, or anything `child!` accepts.
#[doc(hidden)]
#[macro_export]
macro_rules! content {
    ($e:expr) => {{
        #[allow(unused_imports)]
        use $crate::{ViaIterResult as _, ViaResult as _};
        (&mut $crate::Slot(Some($e))).rsx_result()
    }};
}

/// Give a component's result a React `key`, whatever it returned. React has
/// keys on elements only, so anything else is put in a keyed fragment.
#[doc(hidden)]
pub fn keyed(node: Node, key: impl ToString) -> Node {
    match node {
        Node::Element(_) | Node::Suspense(_) => node.key(key),
        other => rust_rsc::el(render::FRAGMENT, (), [other]).key(key),
    }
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

#[doc(hidden)]
pub trait ViaFuture {
    fn rsx_node(&mut self) -> Node;
}
impl<T> ViaFuture for &mut Slot<T>
where
    T: Future + Send + 'static,
    T::Output: IntoRenderResult,
{
    #[track_caller]
    fn rsx_node(&mut self) -> Node {
        rust_rsc::lazy(self.0.take().expect("used once"))
    }
}

#[doc(hidden)]
pub trait ViaResult {
    fn rsx_result(&mut self) -> Result<Node, RenderError>;
}
impl<T: IntoRenderResult> ViaResult for Slot<T> {
    fn rsx_result(&mut self) -> Result<Node, RenderError> {
        self.0.take().expect("used once").into_render_result()
    }
}

#[doc(hidden)]
pub trait ViaIterResult {
    fn rsx_result(&mut self) -> Result<Node, RenderError>;
}
impl<T> ViaIterResult for &mut Slot<T>
where
    T: IntoIterator,
    T::Item: IntoNode,
{
    fn rsx_result(&mut self) -> Result<Node, RenderError> {
        Ok(rust_rsc::list(self.0.take().expect("used once")))
    }
}
