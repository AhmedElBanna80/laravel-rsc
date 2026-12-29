//! Looks at what a page or a component shows, in a normal Rust test.
//!
//! ```ignore
//! #[laravel::test]
//! async fn a_film_has_its_reviews() {
//!     let page = inertia_rsc::testing::show(pages::film(heat())).await?;
//!     page.at_first().assert_see("Loading reviews…");
//!     page.assert_see("A classic").assert_dont_see("Loading reviews…");
//!     assert_eq!(page.find("Link").prop("href"), "/films");
//!     Ok(())
//! }
//! ```

use futures_util::future::{try_join_all, BoxFuture};
use futures_util::FutureExt;
use serde_json::{json, Map, Value as Json};

use crate::render::FRAGMENT;
use crate::rust_rsc::{ElementType, IntoNode, Lazy, LazyState, Node, Props, RenderError, Value};

/// What a component shows, or a part of that.
#[derive(Clone, Debug)]
pub struct Shown {
    parts: Vec<Part>,
    /// The part itself, when it was found by its name.
    found: Option<(String, Map<String, Json>)>,
}

#[derive(Clone, Debug)]
enum Part {
    Text(String),
    Tag(String, Map<String, Json>, Vec<Part>),
    /// The fallback, and what comes in its place.
    Slow(Vec<Part>, Vec<Part>),
}

/// Runs a component and waits for its slow parts. A part that fails is the error of all.
///
/// Client components are not run: what is known of them is their props and what is between their tags.
///
/// # Errors
///
/// The first error of a component in it.
pub async fn show(node: impl IntoNode) -> laravel::Result<Shown> {
    let (parts, _) = parts(node.into_node()).await.map_err(as_laravel)?;
    Ok(Shown { parts, found: None })
}

fn as_laravel(error: RenderError) -> laravel::Error {
    match error.laravel {
        Some(error) => error,
        None => crate::RenderFailed::now(error.message).into(),
    }
}

impl Shown {
    /// As it is before the slow parts have come: with the fallback of each `<Suspense>` that waits.
    #[must_use]
    pub fn at_first(&self) -> Self {
        fn first(parts: &[Part]) -> Vec<Part> {
            let part = |part: &Part| match part {
                Part::Slow(fallback, _) => first(fallback),
                Part::Tag(name, props, children) => {
                    vec![Part::Tag(name.clone(), props.clone(), first(children))]
                }
                Part::Text(_) => vec![part.clone()],
            };
            parts.iter().flat_map(part).collect()
        }
        Self {
            parts: first(&self.parts),
            found: self.found.clone(),
        }
    }

    /// The text that a visitor reads. Blocks such as `<p>` and `<li>` have a space between them.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::new();
        write_text(&self.parts, &mut out);
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The first element that fits: `h1`, `.price`, `li.sold`, `#total`, or a client component by its name.
    ///
    /// # Panics
    ///
    /// When there is none.
    #[must_use]
    #[track_caller]
    pub fn find(&self, what: &str) -> Self {
        let mut all = self.find_all(what);
        assert!(!all.is_empty(), "there is no `{what}` in: {}", self.text());
        all.swap_remove(0)
    }

    /// All elements that fit, in their order. See [`find`](Self::find).
    #[must_use]
    pub fn find_all(&self, what: &str) -> Vec<Self> {
        let mut found = Vec::new();
        find(&self.parts, what, &mut found);
        found
    }

    /// A prop of the element that was found, as JSON. `null` when it does not have it.
    #[must_use]
    pub fn prop(&self, name: &str) -> &Json {
        let (_, props) = self
            .found
            .as_ref()
            .expect("`prop` is for what `find` gives");
        props.get(name).unwrap_or(&Json::Null)
    }

    /// # Panics
    ///
    /// When a visitor does not read `text` anywhere.
    #[track_caller]
    pub fn assert_see(&self, text: &str) -> &Self {
        let all = self.text();
        assert!(all.contains(text), "`{text}` is not in: {all}");
        self
    }

    /// # Panics
    ///
    /// When a visitor reads `text`.
    #[track_caller]
    pub fn assert_dont_see(&self, text: &str) -> &Self {
        let all = self.text();
        assert!(!all.contains(text), "`{text}` is in: {all}");
        self
    }
}

/// These do not start a new line.
const INLINE: [&str; 16] = [
    "a", "abbr", "b", "bdi", "cite", "code", "em", "i", "kbd", "mark", "s", "small", "span",
    "strong", "sub", "sup",
];
/// These are not read.
const HIDDEN: [&str; 6] = ["Head", "Script", "script", "style", "template", "title"];

fn write_text(parts: &[Part], out: &mut String) {
    for part in parts {
        match part {
            Part::Text(text) => out.push_str(text),
            Part::Slow(_, content) => write_text(content, out),
            Part::Tag(name, ..) if HIDDEN.contains(&name.as_str()) => {}
            Part::Tag(name, _, children) => {
                let block = !INLINE.contains(&name.as_str()) && name != "Link";
                if block {
                    out.push(' ');
                }
                write_text(children, out);
                if block {
                    out.push(' ');
                }
            }
        }
    }
}

fn find(parts: &[Part], what: &str, found: &mut Vec<Shown>) {
    for part in parts {
        match part {
            Part::Text(_) => {}
            Part::Slow(_, content) => find(content, what, found),
            Part::Tag(name, props, children) => {
                if fits(name, props, what) {
                    found.push(Shown {
                        parts: children.clone(),
                        found: Some((name.clone(), props.clone())),
                    });
                }
                find(children, what, found);
            }
        }
    }
}

fn fits(name: &str, props: &Map<String, Json>, what: &str) -> bool {
    let has = |prop: &str| props.get(prop).and_then(Json::as_str).unwrap_or_default();
    if let Some(id) = what.strip_prefix('#') {
        return has("id") == id;
    }
    let mut wanted = what.split('.');
    let tag = wanted.next().unwrap_or_default();
    (tag.is_empty() || tag == name)
        && wanted.all(|class| has("className").split_whitespace().any(|own| own == class))
}

type Parts = Result<(Vec<Part>, bool), RenderError>;

/// With `true` when something in it was waited for, outside a `<Suspense>` of its own.
fn parts(node: Node) -> BoxFuture<'static, Parts> {
    async move {
        Ok(match node {
            Node::Empty | Node::Passed(_) => (Vec::new(), false),
            Node::Text(text) => (vec![Part::Text(text.into_owned())], false),
            Node::Number(number) => (vec![Part::Text(number.to_string())], false),
            Node::Fragment(nodes) | Node::List(nodes) => all(nodes).await?,
            Node::Lazy(Lazy(LazyState::Future(later), _)) => (parts(later.await?).await?.0, true),
            Node::Lazy(_) => (Vec::new(), true),
            Node::Data(_) => (Vec::new(), false),
            Node::Suspense(boundary) => {
                let (content, slow) = parts(boundary.content).await?;
                if slow {
                    let (fallback, _) = parts(boundary.fallback).await?;
                    (vec![Part::Slow(fallback, content)], false)
                } else {
                    (content, false)
                }
            }
            Node::Element(element) => {
                let name = match element.kind {
                    ElementType::Host(tag) if tag == FRAGMENT => {
                        return all(element.children).await
                    }
                    ElementType::Host(tag) => tag,
                    ElementType::Client(client) => client.id,
                };
                let (mut children, mut slow) = all(element.children).await?;
                let mut props = Map::new();
                for (key, value) in element.props.into_entries() {
                    match value {
                        // What it shows somewhere, such as `children` or a `fallback` of its own.
                        Value::Node(node) => {
                            let (more, waited) = parts(node).await?;
                            slow |= waited;
                            children.extend(more);
                        }
                        value => {
                            props.insert(key.into_owned(), json(value).await?);
                        }
                    }
                }
                (vec![Part::Tag(name.into_owned(), props, children)], slow)
            }
        })
    }
    .boxed()
}

/// At the same time, as on a page.
async fn all(nodes: Vec<Node>) -> Parts {
    let all = try_join_all(nodes.into_iter().map(parts)).await?;
    let slow = all.iter().any(|(_, slow)| *slow);
    Ok((all.into_iter().flat_map(|(parts, _)| parts).collect(), slow))
}

fn json(value: Value) -> BoxFuture<'static, Result<Json, RenderError>> {
    async move {
        Ok(match value {
            Value::Null | Value::Undefined => Json::Null,
            Value::Bool(yes) => yes.into(),
            Value::Int(number) => number.into(),
            Value::Float(number) => json!(number),
            Value::String(text) => text.into(),
            Value::Array(items) => Json::Array(try_join_all(items.into_iter().map(json)).await?),
            Value::Object(props) => object(props).await?,
            Value::Node(node) => text_of(node).await?,
            Value::Promise(node) => match *node {
                Node::Lazy(Lazy(LazyState::Future(later), _)) => match later.await? {
                    Node::Data(value) => json(*value).await?,
                    node => text_of(node).await?,
                },
                Node::Data(value) => json(*value).await?,
                node => text_of(node).await?,
            },
        })
    }
    .boxed()
}

async fn text_of(node: Node) -> Result<Json, RenderError> {
    let (parts, _) = parts(node).await?;
    Ok(Shown { parts, found: None }.text().into())
}

async fn object(props: Props) -> Result<Json, RenderError> {
    let mut object = Map::new();
    for (key, value) in props.into_entries() {
        object.insert(key.into_owned(), json(value).await?);
    }
    Ok(Json::Object(object))
}
