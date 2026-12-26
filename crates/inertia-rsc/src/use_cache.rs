//! What `#[use_cache]` turns a function into: the key from its arguments, and content that
//! can be stored.
use std::future::Future;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::OnceLock;

use futures_util::future::{try_join_all, BoxFuture};
use laravel::Result;
use serde::Serialize;
use serde_json::{json, Value as Json};

use crate::actions::{self, Action};
use crate::cache::{find_or_make, CacheValue, Place};
use crate::rust_rsc::{
    ClientReference, Element, ElementType, LazyState, Node, Props, RenderError, SuspenseNode, Value,
};

/// An argument of a [`use_cache`](crate::use_cache) function: anything that implements
/// `Serialize`, an [`Action`], or a struct with `#[derive(CacheProps)]`, which may also
/// have fields of type [`Node`].
///
/// ```compile_fail,E0277
/// #[derive(serde::Serialize)]
/// struct PanelProps {
///     children: inertia_rsc::Node, // needs `#[derive(CacheProps)]`
/// }
/// ```
///
/// ```compile_fail,E0277
/// #[inertia_rsc::use_cache]
/// async fn visits(session: laravel::session::Session) -> laravel::Result<u32> {
///     Ok(1) // The session is of one visitor.
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be an argument of a `#[use_cache]` function",
    note = "arguments are the key of the cache, so they implement `Serialize`",
    note = "props with a `Node` in them, such as `children`, have `#[derive(CacheProps)]` instead"
)]
pub trait CacheProps {
    /// This value in the key.
    #[doc(hidden)]
    fn key(&self) -> Result<Json>;
    /// Takes out what is passed through, and leaves its number.
    #[doc(hidden)]
    fn take(&mut self, _passed: &mut Vec<Node>) {}
}

impl<T: Serialize> CacheProps for T {
    fn key(&self) -> Result<Json> {
        Ok(serde_json::to_value(self)?)
    }
}

impl<Function> CacheProps for Action<Function> {
    fn key(&self) -> Result<Json> {
        Ok(Json::String(self.row()))
    }
}

/// Not a part of the key: the function cannot look into it.
impl CacheProps for Node {
    fn key(&self) -> Result<Json> {
        Ok(Json::Null)
    }
    fn take(&mut self, passed: &mut Vec<Node>) {
        let number = passed.len();
        passed.push(std::mem::replace(self, Node::Passed(number)));
    }
}

/// One call of a cached function.
#[doc(hidden)]
pub struct CacheCall {
    name: &'static str,
    arguments: Vec<Json>,
    passed: Vec<Node>,
    failed: Option<laravel::Error>,
}

impl CacheCall {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            arguments: Vec::new(),
            passed: Vec::new(),
            failed: None,
        }
    }

    #[must_use]
    pub fn argument(mut self, value: &mut impl CacheProps) -> Self {
        match value.key() {
            Ok(key) => self.arguments.push(key),
            Err(error) => self.failed = Some(error),
        }
        value.take(&mut self.passed);
        self
    }

    pub async fn run<T, F, Fut>(self, make: F) -> Result<T>
    where
        T: CacheValue + Passes,
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = Result<T>> + Send + 'static,
    {
        if let Some(error) = self.failed {
            return Err(error);
        }
        // The language and the address are what Laravel's helpers know without an argument.
        let arguments = json!([
            self.name,
            laravel::lang::locale(),
            laravel::url::to("/"),
            self.arguments
        ])
        .to_string();
        let mut hasher = DefaultHasher::new();
        (build(), &arguments).hash(&mut hasher);
        let place = Place {
            key: format!("inertia-rsc:use_cache:{:016x}", hasher.finish()),
            arguments,
            tags: Vec::new(),
            life: None,
        };
        let mut value = find_or_make(place, make).await?;
        value.pass(&mut self.passed.into_iter().map(Some).collect::<Vec<_>>());
        Ok(value)
    }
}

/// Another program makes other content, so it does not use what an older one has stored.
pub(crate) fn build() -> u64 {
    static BUILD: OnceLock<u64> = OnceLock::new();
    *BUILD.get_or_init(|| {
        // On Linux this is the running program, also after a deploy has replaced the file.
        let running = std::path::PathBuf::from("/proc/self/exe");
        let path = Some(running)
            .filter(|path| path.exists())
            .or_else(|| std::env::current_exe().ok());
        let mut hasher = DefaultHasher::new();
        let read = path.and_then(|path| {
            if cfg!(debug_assertions) {
                // Large, slow to read, and only on this computer.
                let file = path.metadata().ok()?;
                (file.len(), file.modified().ok()?).hash(&mut hasher);
            } else {
                std::fs::read(path).ok()?.hash(&mut hasher);
            }
            Some(())
        });
        if read.is_none() {
            laravel::str::random(20).hash(&mut hasher);
        }
        hasher.finish()
    })
}

/// Puts back what was passed through.
#[doc(hidden)]
pub trait Passes {
    fn pass(&mut self, _passed: &mut [Option<Node>]) {}
}
impl<T: Serialize> Passes for T {}
impl Passes for Node {
    fn pass(&mut self, passed: &mut [Option<Node>]) {
        if passed.is_empty() {
            return;
        }
        if let Node::Passed(number) = self {
            *self = passed
                .get_mut(*number)
                .and_then(Option::take)
                .unwrap_or(Node::Empty);
            return; // It may have numbers of its own, for a component around this one.
        }
        each_node(self, &mut |node| node.pass(passed));
    }
}

/// Calls `visit` for the nodes directly in this one.
fn each_node<'a>(node: &'a mut Node, visit: &mut impl FnMut(&'a mut Node)) {
    match node {
        Node::Element(element) => {
            for (_, value) in element.props.iter_mut() {
                each_in_value(value, visit);
            }
            element.children.iter_mut().for_each(visit);
        }
        Node::Fragment(nodes) | Node::List(nodes) => nodes.iter_mut().for_each(visit),
        Node::Suspense(boundary) => {
            visit(&mut boundary.fallback);
            visit(&mut boundary.content);
        }
        Node::Empty | Node::Text(_) | Node::Number(_) | Node::Lazy(_) | Node::Passed(_) => {}
    }
}

fn each_in_value<'a>(value: &'a mut Value, visit: &mut impl FnMut(&'a mut Node)) {
    match value {
        Value::Node(node) => visit(node),
        Value::Array(items) => {
            for item in items {
                each_in_value(item, visit);
            }
        }
        Value::Object(props) => {
            for (_, value) in props.iter_mut() {
                each_in_value(value, visit);
            }
        }
        _ => {}
    }
}

impl CacheValue for Node {
    fn settle(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let mut slow = Vec::new();
            find_slow(self, &mut slow);
            try_join_all(slow.into_iter().map(settle_one)).await?;
            Ok(())
        })
    }

    fn write(&self) -> Result<Json> {
        write(self)
    }

    fn read(value: Json) -> Option<Self> {
        read(value)
    }
}

fn find_slow<'a>(node: &'a mut Node, slow: &mut Vec<&'a mut Node>) {
    if matches!(node, Node::Lazy(_)) {
        slow.push(node);
    } else {
        each_node(node, &mut |node| find_slow(node, slow));
    }
}

async fn settle_one(node: &mut Node) -> Result<()> {
    if let Node::Lazy(lazy) = std::mem::replace(node, Node::Empty) {
        let LazyState::Future(future) = lazy.0 else {
            return Err(laravel::Error::msg("content was cached after it was sent"));
        };
        *node = future.await.map_err(|error: RenderError| {
            let message = error.message;
            error
                .laravel
                .unwrap_or_else(|| laravel::Error::msg(message))
        })?;
        // What it gave may have slow parts too.
        node.settle().await?;
    }
    Ok(())
}

// A text is a JSON string, and whatever JSON has no form for is a list that starts with a
// letter.

fn write(node: &Node) -> Result<Json> {
    Ok(match node {
        Node::Empty => Json::Null,
        Node::Text(text) => json!(text),
        Node::Number(number) => write_number(*number),
        Node::Element(element) => {
            let props = write_props(&element.props)?;
            let children = write_all(&element.children)?;
            match &element.kind {
                ElementType::Host(tag) => json!(["e", tag, element.key, props, children]),
                ElementType::Client(ClientReference { id, export }) => {
                    json!(["c", id, export, element.key, props, children])
                }
            }
        }
        Node::Fragment(nodes) => json!(["f", write_all(nodes)?]),
        Node::List(nodes) => json!(["l", write_all(nodes)?]),
        Node::Suspense(boundary) => json!([
            "s",
            boundary.key,
            write(&boundary.fallback)?,
            write(&boundary.content)?
        ]),
        Node::Passed(number) => json!(["p", number]),
        Node::Lazy(_) => return Err(laravel::Error::msg("a slow part was not awaited")),
    })
}

fn write_all(nodes: &[Node]) -> Result<Json> {
    nodes
        .iter()
        .map(write)
        .collect::<Result<_>>()
        .map(Json::Array)
}

/// As text where JSON would lose something.
fn write_number(number: f64) -> Json {
    if number.fract() == 0.0 && number.abs() < 1e15 && !(number == 0.0 && number.is_sign_negative())
    {
        #[allow(clippy::cast_possible_truncation)]
        return json!(number as i64);
    }
    json!(["n", number.to_string()])
}

fn write_props(props: &Props) -> Result<Json> {
    let props = props
        .iter()
        .map(|(name, value)| Ok(json!([name, write_value(value)?])));
    props.collect::<Result<_>>().map(Json::Array)
}

fn write_value(value: &Value) -> Result<Json> {
    Ok(match value {
        Value::Null => Json::Null,
        Value::Undefined => json!(["u"]),
        Value::Bool(value) => json!(value),
        Value::Int(value) => json!(value),
        Value::Float(value) => write_number(*value),
        Value::String(text) => match actions::row_in(text) {
            Some(row) => json!(["x", row]),
            None => json!(text),
        },
        Value::Array(items) => {
            let items = items.iter().map(write_value).collect::<Result<Vec<_>>>()?;
            json!(["a", items])
        }
        Value::Object(props) => json!(["o", write_props(props)?]),
        Value::Node(node) => json!(["e", write(node)?]),
    })
}

/// The first item and the others, of a list that has `length` of them.
fn parts<const LENGTH: usize>(items: Vec<Json>) -> Option<[Json; LENGTH]> {
    items.try_into().ok()
}

fn string(value: Json) -> Option<String> {
    match value {
        Json::String(text) => Some(text),
        _ => None,
    }
}

fn list(value: Json) -> Option<Vec<Json>> {
    match value {
        Json::Array(items) => Some(items),
        _ => None,
    }
}

fn read_number(text: &Json) -> Option<f64> {
    text.as_str()?.parse().ok()
}

fn read(value: Json) -> Option<Node> {
    let items = match value {
        Json::Null => return Some(Node::Empty),
        Json::String(text) => return Some(Node::Text(text)),
        Json::Number(number) => return number.as_f64().map(Node::Number),
        Json::Array(items) => items,
        _ => return None,
    };
    let element = |kind, key: Json, props, children| {
        Some(Node::Element(Box::new(Element {
            kind,
            key: string(key),
            props: read_props(props)?,
            children: read_all(children)?,
        })))
    };
    let kind = items.first()?.as_str()?.to_owned();
    match kind.as_str() {
        "e" => {
            let [_, tag, key, props, children] = parts(items)?;
            element(ElementType::Host(string(tag)?), key, props, children)
        }
        "c" => {
            let [_, id, export, key, props, children] = parts(items)?;
            let reference = ClientReference {
                id: string(id)?,
                export: string(export)?,
            };
            element(ElementType::Client(reference), key, props, children)
        }
        "f" => parts(items).and_then(|[_, nodes]| Some(Node::Fragment(read_all(nodes)?))),
        "l" => parts(items).and_then(|[_, nodes]| Some(Node::List(read_all(nodes)?))),
        "s" => {
            let [_, key, fallback, content] = parts(items)?;
            Some(Node::Suspense(Box::new(SuspenseNode {
                key: string(key),
                fallback: read(fallback)?,
                content: read(content)?,
            })))
        }
        "p" => {
            let [_, number] = parts(items)?;
            usize::try_from(number.as_u64()?).ok().map(Node::Passed)
        }
        "n" => parts(items).and_then(|[_, text]| Some(Node::Number(read_number(&text)?))),
        _ => None,
    }
}

fn read_all(nodes: Json) -> Option<Vec<Node>> {
    list(nodes)?.into_iter().map(read).collect()
}

fn read_props(props: Json) -> Option<Props> {
    let mut read = Vec::new();
    for prop in list(props)? {
        let [name, value] = parts(list(prop)?)?;
        read.push((string(name)?, read_value(value)?));
    }
    Some(Props::from_entries(read))
}

fn read_value(value: Json) -> Option<Value> {
    let items = match value {
        Json::Null => return Some(Value::Null),
        Json::Bool(value) => return Some(Value::Bool(value)),
        Json::Number(number) => return number.as_i64().map(Value::Int),
        Json::String(text) => return Some(Value::String(text)),
        Json::Array(items) => items,
        Json::Object(_) => return None,
    };
    let kind = items.first()?.as_str()?.to_owned();
    if kind == "u" {
        return Some(Value::Undefined);
    }
    let [_, value] = parts(items)?;
    match kind.as_str() {
        "n" => read_number(&value).map(Value::Float),
        "x" => string(value).map(|row| Value::String(actions::mark(&row))),
        "a" => {
            let items: Option<_> = list(value)?.into_iter().map(read_value).collect();
            items.map(Value::Array)
        }
        "o" => read_props(value).map(Value::Object),
        "e" => read(value).map(Value::Node),
        _ => None,
    }
}
