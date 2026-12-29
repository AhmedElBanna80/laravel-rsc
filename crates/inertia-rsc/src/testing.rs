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

use std::future::{poll_fn, Future as _};
use std::pin::pin;
use std::task::Poll;

use laravel::testing::{MakesHttpRequests, TestRequest, TestResponse};

use futures_util::future::{try_join_all, BoxFuture};
use futures_util::FutureExt;
use serde_json::{Map, Value as Json};
use tokio::task::coop::{consume_budget, has_budget_remaining};

use crate::actions::{Action, Form, FormData};
use crate::call::{ACTION, ARGS_FIELD};
use crate::render::FRAGMENT;
use crate::rust_rsc::{
    ElementType, IntoNode, Lazy, LazyFuture, LazyState, Node, RenderError, Value,
};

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
    Tag(Tag),
    /// The fallback, and what comes in its place.
    Slow(Vec<Part>, Vec<Part>),
}

#[derive(Clone, Debug)]
struct Tag {
    name: String,
    /// A client component, by its name.
    client: bool,
    props: Map<String, Json>,
    children: Vec<Part>,
}

impl Tag {
    fn is_hidden(&self) -> bool {
        let name = self.name.as_str();
        if self.client {
            return HIDDEN_CLIENTS.contains(&name);
        }
        let hidden = match self.props.get("hidden") {
            Some(Json::Bool(hidden)) => *hidden,
            Some(Json::String(how)) => !how.is_empty(), // `until-found`; React leaves an empty one out.
            _ => false,
        };
        hidden || HIDDEN.contains(&name)
    }
}

/// Runs a component and waits for its slow parts. A part that fails is the error of all.
///
/// Client components are not run: what is known of them is their props and what is between their tags.
///
/// # Errors
///
/// The first error of a component in it.
pub async fn show(node: impl IntoNode) -> laravel::Result<Shown> {
    let (parts, _) = parts(node.into_node(), false).await.map_err(as_laravel)?;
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
    ///
    /// This is what is there after a click on a link. The first document of a visit has all of it at once when there is an
    /// async component outside `<Suspense>`.
    #[must_use]
    pub fn at_first(&self) -> Self {
        fn first(parts: &[Part]) -> Vec<Part> {
            let part = |part: &Part| match part {
                Part::Slow(fallback, _) => first(fallback),
                Part::Tag(tag) => {
                    let mut tag = tag.clone();
                    tag.children = first(&tag.children);
                    vec![Part::Tag(tag)]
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
        words(&out)
    }

    /// The first element that fits: `h1`, `.price`, `li.sold`, `#total`, or a client component by its name.
    /// `main li` is one inside another, and `h1, h2` one of both. In `dangerouslySetInnerHTML` nothing is found.
    ///
    /// # Panics
    ///
    /// When there is none, or when `what` has something else of CSS.
    #[must_use]
    #[track_caller]
    pub fn find(&self, what: &str) -> Self {
        let mut all = self.find_all(what);
        assert!(!all.is_empty(), "there is no `{what}` in: {}", self.text());
        all.swap_remove(0)
    }

    /// All elements that fit, in their order. See [`find`](Self::find).
    ///
    /// # Panics
    ///
    /// When `what` has something else of CSS.
    #[must_use]
    #[track_caller]
    pub fn find_all(&self, what: &str) -> Vec<Self> {
        let mut found = Vec::new();
        find(
            &self.parts,
            &Selector::new(what),
            &mut Vec::new(),
            &mut found,
        );
        found
    }

    /// A prop of the element that was found, as JSON. `null` when it does not have it. Of markup it is the text.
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
        assert!(all.contains(&words(text)), "`{text}` is not in: {all}");
        self
    }

    /// # Panics
    ///
    /// When a visitor reads `text`.
    #[track_caller]
    pub fn assert_dont_see(&self, text: &str) -> &Self {
        let all = self.text();
        assert!(!all.contains(&words(text)), "`{text}` is in: {all}");
        self
    }
}

/// Calls an action as its component does, on the page at `address`. The arguments are bound first, so that they have
/// the right types:
///
/// ```ignore
/// #[laravel::test(app = app)]
/// async fn a_film_is_rated(app: Application) {
///     let response = testing::action(&app, "/films/1", rate.bind(1).bind(5)).acting_as(&ann().await).await;
///     response.assert_ok();
///     assert_eq!(testing::answer(&response).result, 4.5);
/// }
/// ```
///
/// What comes back is Laravel's own test request: `acting_as`, `with_session` and the rest work, and so do
/// `assert_forbidden` and `assert_invalid` on the response. The page's middleware runs, and the page is made again
/// as after a call by a browser.
#[track_caller]
pub fn action<Output>(
    app: &impl MakesHttpRequests,
    address: &str,
    action: Action<fn() -> Output>,
) -> TestRequest {
    let (id, args) = action.into_call();
    // Not JSON: Laravel would take the arguments for the request's input.
    call(app, address, &id)
        .header("Content-Type", "application/x-rsc-action")
        .body(Json::Array(args).to_string())
}

/// [`action`] for one that takes a form, with the texts in its fields. The form comes last, and what comes before it is bound:
/// `testing::submit(&app, "/films/1", add_review.bind(1), [("name", "Ann")])`.
///
/// # Panics
///
/// When there is a `$` at the start of the name of a field.
#[track_caller]
pub fn submit<Output>(
    app: &impl MakesHttpRequests,
    address: &str,
    action: Action<fn(FormData) -> Output>,
    fields: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
) -> TestRequest {
    let (id, mut args) = action.into_call();
    args.push(serde_json::json!({ (Form::MARK): 0 }));
    let args = (ARGS_FIELD.to_owned(), Json::Array(args).to_string());
    let fields = fields.into_iter().map(|(name, value)| {
        let name = name.into();
        assert!(!name.starts_with('$'), "`{name}`: such fields are React's");
        (name, value.into())
    });
    // As a browser sends every new line.
    let lines = |text: String| {
        text.replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\n', "\r\n")
    };
    let fields = fields.map(|(name, value)| (name, lines(value)));
    let boundary = format!("rsc{}", laravel::str::random(32));
    let mut body = String::new();
    for (name, value) in fields.chain([args]) {
        // As a browser does.
        let name = name
            .replace('"', "%22")
            .replace('\r', "%0D")
            .replace('\n', "%0A");
        body += &format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
    }
    call(app, address, &id)
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body + "--" + &boundary + "--\r\n")
}

#[track_caller]
fn call(app: &impl MakesHttpRequests, address: &str, id: &str) -> TestRequest {
    let and = if address.contains('?') { '&' } else { '?' };
    app.post(format!("{address}{and}{ACTION}={id}"))
        .header("X-Rsc-Action", "1")
        .header("Accept", "application/json")
        .header("Sec-Fetch-Site", "same-origin")
}

/// What an [`action`] did, from its response.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Answer {
    /// What it returned, as JSON. `null` after a [`redirect`](crate::redirect).
    pub result: Json,
    /// Where it sent the visitor.
    pub redirect: Option<String>,
}

/// Reads the response of an [`action`] or a [`submit`].
///
/// # Panics
///
/// When the action failed, or was not reached.
#[must_use]
#[track_caller]
pub fn answer(response: &TestResponse) -> Answer {
    response.assert_ok();
    let text = response.text();
    let head = text.lines().next().unwrap_or_default();
    let head = response
        .header("X-Rsc-Action")
        .and_then(|_| serde_json::from_str::<Json>(head).ok());
    let Some(mut head) = head else {
        panic!("this was not answered by an action, but with: {text}");
    };
    Answer {
        result: head["result"].take(),
        redirect: head["redirect"].as_str().map(ToOwned::to_owned),
    }
}

/// These do not start a new line.
const INLINE: [&str; 35] = [
    "a", "abbr", "acronym", "b", "bdi", "bdo", "big", "cite", "code", "data", "del", "dfn", "em",
    "font", "i", "ins", "kbd", "label", "mark", "output", "q", "rp", "rt", "ruby", "s", "samp",
    "small", "span", "strong", "sub", "sup", "time", "u", "var", "wbr",
];
/// These are not read.
const HIDDEN: [&str; 5] = ["noscript", "script", "style", "template", "title"];
/// The same, of this library.
const HIDDEN_CLIENTS: [&str; 2] = ["Head", "Script"];

fn is_block(tag: &str) -> bool {
    !INLINE.contains(&tag) && !tag.contains('-')
}

fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn write_text(parts: &[Part], out: &mut String) {
    for part in parts {
        match part {
            Part::Text(text) => out.push_str(text),
            Part::Slow(_, content) => write_text(content, out),
            Part::Tag(tag) if tag.is_hidden() => {}
            Part::Tag(tag) => {
                // What a client component puts around its children is not known here.
                let block = !tag.client && is_block(&tag.name);
                if block {
                    out.push(' ');
                }
                write_text(&tag.children, out);
                if block {
                    out.push(' ');
                }
            }
        }
    }
}

/// What a visitor reads of the HTML in `dangerouslySetInnerHTML`.
fn text_of_html(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        write_unescaped(&rest[..at], &mut out);
        rest = &rest[at..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.split_once("-->").map_or("", |(_, after)| after);
            continue;
        }
        let name = rest[1..].trim_start_matches('/');
        let name = name
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name.is_empty() && !rest.starts_with("<!") {
            out.push('<');
            rest = &rest[1..];
            continue;
        }
        let closes = rest.starts_with("</");
        rest = after_tag(rest);
        if !closes && HIDDEN.contains(&name.as_str()) {
            let end = format!("</{name}");
            // ASCII only, so that every place in it is the same one in `rest`.
            let lower = rest.to_ascii_lowercase();
            rest = lower.find(&end).map_or("", |at| after_tag(&rest[at..]));
        }
        if is_block(&name) {
            out.push(' ');
        }
    }
    write_unescaped(rest, &mut out);
    out
}

/// Behind the `>` that ends this tag. One in a quoted attribute does not.
fn after_tag(html: &str) -> &str {
    let mut quote = None;
    for (at, c) in html.char_indices() {
        match (quote, c) {
            (None, '>') => return &html[at + 1..],
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), _) if open == c => quote = None,
            _ => {}
        }
    }
    ""
}

/// With the characters that `&…;` stand for. Of the names only the usual ones are known.
fn write_unescaped(text: &str, out: &mut String) {
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let known = rest.split_once(';').and_then(|(name, after)| {
            let number = |digits: &str, base| {
                u32::from_str_radix(digits, base)
                    .ok()
                    .and_then(char::from_u32)
            };
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                "euro" => '€',
                "copy" => '©',
                "hellip" => '…',
                "ndash" => '–',
                "mdash" => '—',
                _ => {
                    let digits = name.strip_prefix('#')?;
                    match digits.strip_prefix(['x', 'X']) {
                        Some(hex) => number(hex, 16)?,
                        None => number(digits, 10)?,
                    }
                }
            };
            Some((c, after))
        });
        match known {
            Some((c, after)) => {
                out.push(c);
                rest = after;
            }
            None => out.push('&'),
        }
    }
    out.push_str(rest);
}

/// `main li.sold, #total`: one of several, each a way down to the element.
struct Selector(Vec<Vec<Simple>>);

#[derive(Default)]
struct Simple {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
}

/// Ends of a selector that would otherwise be taken for the name of a class such as `md:flex`.
#[rustfmt::skip]
const PSEUDO: [&str; 56] = [
    "active", "after", "any-link", "autofill", "backdrop", "before", "checked", "closed", "current", "default", "defined",
    "disabled", "empty", "enabled", "first-child", "first-letter", "first-line", "first-of-type", "focus", "focus-visible",
    "focus-within", "fullscreen", "future", "hover", "in-range", "indeterminate", "invalid", "last-child", "last-of-type",
    "link", "marker", "modal", "only-child", "only-of-type", "open", "optional", "out-of-range", "past", "paused",
    "placeholder", "placeholder-shown", "playing", "popover-open", "read-only", "read-write", "required", "root", "scope",
    "selection", "target", "target-text", "user-invalid", "user-valid", "valid", "visited", "file-selector-button",
];

impl Selector {
    /// # Panics
    ///
    /// When it has something that is not known here. It would find nothing, and a test that expects nothing would pass.
    #[track_caller]
    fn new(what: &str) -> Self {
        let mut any = Vec::new();
        for one in what.split(',') {
            let mut way = Vec::new();
            for simple in one.split_whitespace() {
                match Simple::new(simple) {
                    Some(simple) => way.push(simple),
                    None => panic!("`{simple}` in `{what}` is not known here: use tags, names of client components, `.class`, `#id`, spaces and commas"),
                }
            }
            assert!(!way.is_empty(), "`{what}` does not say what to look for");
            any.push(way);
        }
        Self(any)
    }

    fn fits(&self, tag: &Tag, above: &[&Tag]) -> bool {
        self.0.iter().any(|way| {
            let Some((last, before)) = way.split_last() else {
                return false;
            };
            let mut above = above.iter().rev();
            last.fits(tag)
                && before
                    .iter()
                    .rev()
                    .all(|simple| above.any(|tag| simple.fits(tag)))
        })
    }
}

impl Simple {
    fn new(text: &str) -> Option<Self> {
        let mut simple = Self::default();
        let start = text.find(['.', '#']).unwrap_or(text.len());
        let (tag, mut rest) = text.split_at(start);
        // `/` is in the name of a client component in a folder.
        let is_name = |name: &str, others: &[char]| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_' || others.contains(&c))
        };
        if !tag.is_empty() {
            simple.tag = Some(tag.to_owned())
                .filter(|tag| is_name(tag, &['/']))?
                .into();
        }
        while let Some(kind) = rest.chars().next() {
            rest = &rest[1..];
            let end = rest.find(['.', '#']).unwrap_or(rest.len());
            let name = &rest[..end];
            rest = &rest[end..];
            if kind == '#' {
                if !is_name(name, &[':']) || simple.id.replace(name.to_owned()).is_some() {
                    return None;
                }
            } else {
                let pseudo = name
                    .rsplit_once(':')
                    .is_some_and(|(_, end)| PSEUDO.contains(&end));
                if pseudo || name.contains("::") || !is_name(name, &[':', '/']) {
                    return None;
                }
                simple.classes.push(name.to_owned());
            }
        }
        Some(simple)
    }

    fn fits(&self, tag: &Tag) -> bool {
        let has = |prop: &str| {
            tag.props
                .get(prop)
                .and_then(Json::as_str)
                .unwrap_or_default()
        };
        let class = |class: &String| {
            let mut own = has("className")
                .split_whitespace()
                .chain(has("class").split_whitespace());
            own.any(|own| own == class)
        };
        self.tag.as_ref().is_none_or(|name| *name == tag.name)
            && self.id.as_ref().is_none_or(|id| has("id") == id)
            && self.classes.iter().all(class)
    }
}

fn find<'a>(parts: &'a [Part], what: &Selector, above: &mut Vec<&'a Tag>, found: &mut Vec<Shown>) {
    for part in parts {
        match part {
            Part::Text(_) => {}
            Part::Slow(_, content) => find(content, what, above, found),
            Part::Tag(tag) => {
                if what.fits(tag, above) {
                    found.push(Shown {
                        parts: tag.children.clone(),
                        found: Some((tag.name.clone(), tag.props.clone())),
                    });
                }
                above.push(tag);
                find(&tag.children, what, above, found);
                above.pop();
            }
        }
    }
}

/// With `true` when something in it was waited for, outside a `<Suspense>` of its own.
type Parts = Result<(Vec<Part>, bool), RenderError>;

/// `inside`: there is a `<Suspense>` of the app around it.
fn parts(node: Node, inside: bool) -> BoxFuture<'static, Parts> {
    async move {
        Ok(match node {
            Node::Empty | Node::Passed(_) | Node::Data(_) => (Vec::new(), false),
            Node::Text(text) => (vec![Part::Text(text.into_owned())], false),
            Node::Number(number) => (vec![Part::Text(as_in_javascript(number))], false),
            Node::Fragment(nodes) | Node::List(nodes) => all(nodes, inside).await?,
            Node::Lazy(Lazy(LazyState::Future(mut later), _)) => {
                let (node, waited) = come(&mut later).await?;
                let (parts, slow) = parts(node, inside).await?;
                (parts, slow || waited)
            }
            Node::Lazy(_) => (Vec::new(), true),
            // The writer leaves these out too, so that the app's own fallback shows.
            Node::Suspense(boundary) if inside && boundary.is_empty_of_client() => {
                parts(boundary.content, inside).await?
            }
            Node::Suspense(boundary) => {
                let own = inside || !boundary.is_of_client();
                let (content, slow) = parts(boundary.content, own).await?;
                if slow {
                    let (fallback, _) = parts(boundary.fallback, inside).await?;
                    (vec![Part::Slow(fallback, content)], false)
                } else {
                    (content, false)
                }
            }
            Node::Element(element) => {
                let (name, client) = match element.kind {
                    ElementType::Host(tag) if tag == FRAGMENT => {
                        return all(element.children, inside).await
                    }
                    ElementType::Host(tag) => (tag, false),
                    ElementType::Client(client) => (client.id, true),
                };
                let (mut children, mut slow) = all(element.children, inside).await?;
                let mut props = Map::new();
                for (key, value) in element.props.into_entries() {
                    let given = given(value, inside).await?;
                    if !client && key == "dangerouslySetInnerHTML" {
                        let html = given.json.get("__html").and_then(Json::as_str);
                        children.push(Part::Text(text_of_html(html.unwrap_or_default())));
                    }
                    // Markup in a prop is shown somewhere, such as a `fallback` or the panels of tabs.
                    children.extend(given.parts);
                    slow |= given.slow;
                    props.insert(key.into_owned(), given.json);
                }
                let name = name.into_owned();
                let tag = Tag {
                    name,
                    client,
                    props,
                    children,
                };
                (vec![Part::Tag(tag)], slow)
            }
        })
    }
    .boxed()
}

/// What is ready when it is asked for the first time comes with the page. `true` when it was not.
///
/// A database on this computer sometimes answers that fast, and a test must not depend on it. Without tokio's budget,
/// what waits for another thread or for the network has to be asked twice, and so has all else of tokio, such as a lock that
/// is free. A value in the memory cache does not.
async fn come(later: &mut LazyFuture) -> Result<(Node, bool), RenderError> {
    let first = poll_fn(|cx| {
        // The budget is 128. It never ends in `unconstrained`, so this does not wait for that.
        for _ in 0..1024 {
            if !has_budget_remaining() || pin!(consume_budget()).poll(cx).is_pending() {
                break;
            }
        }
        Poll::Ready(later.as_mut().poll(cx))
    });
    match first.await {
        Poll::Ready(node) => Ok((node?, false)),
        Poll::Pending => Ok((later.await?, true)),
    }
}

/// At the same time, as on a page.
async fn all(nodes: Vec<Node>, inside: bool) -> Parts {
    let all = try_join_all(nodes.into_iter().map(|node| parts(node, inside))).await?;
    let slow = all.iter().any(|(_, slow)| *slow);
    Ok((all.into_iter().flat_map(|(parts, _)| parts).collect(), slow))
}

/// A prop: as JSON, and the markup in it.
#[derive(Default)]
struct Given {
    json: Json,
    parts: Vec<Part>,
    slow: bool,
}

impl From<Json> for Given {
    fn from(json: Json) -> Self {
        Self {
            json,
            ..Self::default()
        }
    }
}

fn given(value: Value, inside: bool) -> BoxFuture<'static, Result<Given, RenderError>> {
    async move {
        Ok(match value {
            Value::Null | Value::Undefined => Json::Null.into(),
            Value::Bool(yes) => Json::from(yes).into(),
            Value::Int(number) => Json::from(number).into(),
            Value::Float(number) => as_json(number).into(),
            Value::String(text) => Json::from(text).into(),
            Value::Array(items) => {
                let mut whole = Given::default();
                let mut array = Vec::new();
                for item in try_join_all(items.into_iter().map(|item| given(item, inside))).await? {
                    array.push(item.json);
                    whole.parts.extend(item.parts);
                    whole.slow |= item.slow;
                }
                whole.json = Json::Array(array);
                whole
            }
            Value::Object(props) => {
                let (keys, values): (Vec<_>, Vec<_>) = props.into_entries().into_iter().unzip();
                let mut whole = Given::default();
                let mut object = Map::new();
                let values =
                    try_join_all(values.into_iter().map(|value| given(value, inside))).await?;
                for (key, value) in keys.into_iter().zip(values) {
                    object.insert(key.into_owned(), value.json);
                    whole.parts.extend(value.parts);
                    whole.slow |= value.slow;
                }
                whole.json = Json::Object(object);
                whole
            }
            Value::Node(node) => given_node(node, inside).await?,
            Value::Promise(node) => {
                let (node, waited) = match *node {
                    Node::Lazy(Lazy(LazyState::Future(mut later), _)) => come(&mut later).await?,
                    node => (node, false),
                };
                let mut later = match node {
                    Node::Data(value) => given(*value, inside).await?,
                    node => given_node(node, inside).await?,
                };
                if waited && !later.parts.is_empty() {
                    later.parts = vec![Part::Slow(Vec::new(), later.parts)];
                }
                // The component that reads it with `use` waits, and the `<Suspense>` around that shows its fallback.
                later.slow = waited;
                later
            }
        })
    }
    .boxed()
}

async fn given_node(node: Node, inside: bool) -> Result<Given, RenderError> {
    let (parts, slow) = parts(node, inside).await?;
    let json = Shown {
        parts: parts.clone(),
        found: None,
    };
    let json = json.text().into();
    Ok(Given { json, parts, slow })
}

/// JavaScript has one kind of number: `12.0` is 12 there.
fn as_json(number: f64) -> Json {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        #[allow(clippy::cast_possible_truncation)] // It is whole, and small enough.
        return (number as i64).into();
    }
    if number.is_finite() {
        number.into()
    } else {
        as_in_javascript(number).into()
    }
}

/// `String(number)`, which is what React shows.
fn as_in_javascript(number: f64) -> String {
    let size = number.abs();
    if number.is_nan() {
        "NaN".into()
    } else if number.is_infinite() {
        format!("{}Infinity", if number < 0.0 { "-" } else { "" })
    } else if number == 0.0 {
        "0".into()
    } else if (1e-6..1e21).contains(&size) {
        number.to_string()
    } else {
        let text = format!("{number:e}");
        if size >= 1.0 {
            text.replace('e', "e+")
        } else {
            text
        }
    }
}
