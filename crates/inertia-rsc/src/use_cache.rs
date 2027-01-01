//! What `#[use_cache]` turns a function into: the key from its arguments, and content that
//! can be stored.
use std::collections::BTreeSet;
use std::future::Future;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::AssertUnwindSafe;
use std::sync::{OnceLock, PoisonError, RwLock};

use futures_util::future::{try_join_all, BoxFuture};
use futures_util::FutureExt;
use laravel::Result;
use serde::{Deserialize, Serialize};

use crate::actions::{self, Action};
use crate::cache::{find_or_make, only_make, CacheValue, Of, Place};
use crate::key::key_of;
use crate::rust_rsc::node::Origin;
use crate::rust_rsc::{
    panic_message, ClientReference, Element, ElementType, LazyState, Node, Props, RenderError,
    SuspenseNode, Value,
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
///
/// ```compile_fail
/// #[inertia_rsc::use_cache]
/// async fn greeting() -> laravel::Result<Option<String>> {
///     Ok(laravel::context::get::<String>("name"))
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
    fn key(&self) -> Result<String>;
    /// Takes out what is passed through, and leaves its number.
    #[doc(hidden)]
    fn take(&mut self, _passed: &mut Vec<Node>) {}
}

impl<T: Serialize> CacheProps for T {
    fn key(&self) -> Result<String> {
        Ok(key_of(self)?)
    }
}

impl<Function> CacheProps for Action<Function> {
    fn key(&self) -> Result<String> {
        Ok(self.row())
    }
}

/// Not a part of the key: the function cannot look into it.
impl CacheProps for Node {
    fn key(&self) -> Result<String> {
        Ok(String::new())
    }
    fn take(&mut self, passed: &mut Vec<Node>) {
        let number = passed.len();
        passed.push(std::mem::replace(self, Node::Passed(number)));
    }
}

/// One call of a cached function.
#[doc(hidden)]
pub struct CacheCall {
    name: String,
    arguments: Vec<String>,
    passed: Vec<Node>,
    failed: Option<laravel::Error>,
    private: bool,
    store: Option<&'static str>,
}

impl CacheCall {
    /// `function` has the module, and the type around it if there is one.
    pub fn new<F>(_function: &F, place: &str) -> Self {
        remember(std::any::type_name::<F>());
        Self {
            name: format!("{}:{place}", std::any::type_name::<F>()),
            arguments: Vec::new(),
            passed: Vec::new(),
            failed: None,
            private: false,
            store: None,
        }
    }

    /// Each visitor has a result of their own.
    #[must_use]
    pub fn private(mut self) -> Self {
        self.private = true;
        self
    }

    /// Kept in this store of Laravel's cache.
    #[must_use]
    pub fn store(mut self, name: &'static str) -> Self {
        self.store = Some(name);
        self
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
        // Laravel makes another token when someone signs in or out, so a result never outlives
        // that. Only its hash is kept.
        let visitor = if self.private {
            // A page for everyone leaves room for it, and a cached function has no visitor.
            crate::stored::connection().await;
            laravel::session::csrf_token().ok().map(|token| {
                let mut hasher = DefaultHasher::new();
                (token.as_str(), 1).hash(&mut hasher);
                let first = hasher.finish();
                (token.as_str(), 2).hash(&mut hasher);
                format!("{first:016x}{:016x}", hasher.finish())
            })
        } else {
            None
        };
        // The language and the address are what Laravel's helpers know without an argument.
        let known = (laravel::lang::locale(), laravel::url::to("/"));
        let arguments = (&self.name, known, self.arguments, &visitor);
        let arguments = key_of(&arguments)?;
        let mut hasher = DefaultHasher::new();
        (build(), &arguments).hash(&mut hasher);
        let place = Place {
            key: format!("inertia-rsc:use_cache:{:016x}", hasher.finish()),
            name: self.name,
            arguments,
            tags: Vec::new(),
            life: None,
            store: self.store,
            of: if self.private {
                Of::OneVisitor
            } else {
                Of::Everyone
            },
        };
        let mut value = if self.private && visitor.is_none() {
            only_make(&place, make).await? // There is no session, so nobody to keep it for.
        } else {
            find_or_make(place, make).await?
        };
        value.pass(&mut self.passed.into_iter().map(Some).collect::<Vec<_>>());
        Ok(value)
    }
}

/// Another program makes other content, so it does not use what an older one has stored.
pub(crate) fn build() -> u64 {
    static BUILD: OnceLock<u64> = OnceLock::new();
    let build = *BUILD.get_or_init(|| {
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
    });
    // While you develop, its markup can change without a build.
    build ^ crate::quick_markup::version()
}

/// The functions with `#[use_cache]` that were called, by [`function_of`].
static CACHED: RwLock<BTreeSet<&'static str>> = RwLock::new(BTreeSet::new());

fn remember(make: &'static str) {
    let name = function_of(make);
    if !is_cached(name) {
        let mut cached = CACHED.write().unwrap_or_else(PoisonError::into_inner);
        cached.insert(name);
    }
}

/// Is this future of a cached function? Known after its first call.
pub(crate) fn is_cached(future: &str) -> bool {
    let cached = CACHED.read().unwrap_or_else(PoisonError::into_inner);
    cached.contains(function_of(future))
}

/// `app::Text` for the type of its future, `app::Text::{{closure}}`, and for that of the
/// function that the macro puts in it, `app::Text::{{closure}}::make`.
pub(crate) fn function_of(name: &str) -> &str {
    let name = name.strip_suffix("::make").unwrap_or(name);
    name.trim_end_matches("::{{closure}}")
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
        Node::Data(value) => each_in_value(value, visit),
        Node::Empty | Node::Text(_) | Node::Number(_) | Node::Lazy(_) | Node::Passed(_) => {}
    }
}

fn each_in_value<'a>(value: &'a mut Value, visit: &mut impl FnMut(&'a mut Node)) {
    match value {
        Value::Node(node) => visit(node),
        Value::Promise(node) => visit(node),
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

    fn write(&self) -> Result<String> {
        let mut steps = Vec::new();
        write(self, &mut steps)?;
        Ok(serde_json::to_string(&steps)?)
    }

    fn read(text: &str) -> Option<Self> {
        read(serde_json::from_str(text).ok()?)
    }
}

fn find_slow<'a>(node: &'a mut Node, slow: &mut Vec<&'a mut Node>) {
    if matches!(node, Node::Lazy(_)) {
        slow.push(node);
    } else {
        each_node(node, &mut |node| find_slow(node, slow));
    }
}

/// Waits for the parts that no `<Suspense>` has a fallback for, and leaves the others.
pub(crate) fn settle_outside(node: &mut Node) -> BoxFuture<'_, Result<(), RenderError>> {
    Box::pin(async move {
        let mut slow = Vec::new();
        find_outside(node, &mut slow);
        let settled = slow.into_iter().map(|node| async move {
            let around = wait_for(node).await?;
            settle_outside(node).await.map_err(|mut error| {
                error.within.extend(around.map(|origin| origin.to_string()));
                error
            })
        });
        try_join_all(settled).await?;
        Ok(())
    })
}

fn find_outside<'a>(node: &'a mut Node, slow: &mut Vec<&'a mut Node>) {
    match node {
        Node::Lazy(_) => slow.push(node),
        Node::Element(element) => {
            for (_, value) in element.props.iter_mut() {
                find_outside_in(value, slow);
            }
            for child in &mut element.children {
                find_outside(child, slow);
            }
        }
        Node::Fragment(nodes) | Node::List(nodes) => {
            nodes.iter_mut().for_each(|node| find_outside(node, slow));
        }
        // It is there for a client component, and shows nothing while that waits for a promise.
        Node::Suspense(boundary) if boundary.is_of_client() => {
            let hides = boundary.hides_an_open_promise();
            let Node::Element(element) = &mut boundary.content else {
                return;
            };
            for (_, value) in element.props.iter_mut() {
                match value {
                    Value::Promise(node) => {
                        if hides && matches!(**node, Node::Lazy(_)) {
                            slow.push(node);
                        }
                    }
                    value => find_outside_in(value, slow),
                }
            }
            for child in &mut element.children {
                find_outside(child, slow);
            }
        }
        _ => {}
    }
}

fn find_outside_in<'a>(value: &'a mut Value, slow: &mut Vec<&'a mut Node>) {
    match value {
        Value::Node(node) => find_outside(node, slow),
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| find_outside_in(item, slow)),
        Value::Object(props) => {
            for (_, value) in props.iter_mut() {
                find_outside_in(value, slow);
            }
        }
        _ => {}
    }
}

async fn settle_one(node: &mut Node) -> Result<()> {
    wait_for(node).await.map_err(|error| error.to_laravel())?;
    // What it gave may have slow parts too.
    node.settle().await
}

/// The component that it was, for the errors of those in it.
async fn wait_for(node: &mut Node) -> Result<Option<Origin>, RenderError> {
    let Node::Lazy(lazy) = std::mem::replace(node, Node::Empty) else {
        return Ok(None);
    };
    let LazyState::Future(future) = lazy.0 else {
        return Err(RenderError::new("content was cached after it was sent"));
    };
    let made = AssertUnwindSafe(future).catch_unwind().await;
    let made = made.unwrap_or_else(|panic| Err(RenderError::new(panic_message(&*panic))));
    *node = made.map_err(|mut error| {
        error.within.push(lazy.1.to_string());
        error
    })?;
    Ok(Some(lazy.1))
}

/// A tree as a list of steps, each of which takes what earlier ones have made. Not as nested
/// JSON, which can only be read to a depth of 128. Numbers are the bits of an `f64`, because
/// JSON does not have them all.
#[derive(Serialize, Deserialize)]
enum Step {
    // These make a node.
    #[serde(rename = "0")]
    Empty,
    #[serde(rename = "t")]
    Text(String),
    #[serde(rename = "n")]
    Number(u64),
    /// Tag, key, and how many props and children to take.
    #[serde(rename = "e")]
    Host(String, Option<String>, usize, usize),
    /// Name, export, key, and how many props and children to take.
    #[serde(rename = "c")]
    Client(String, String, Option<String>, usize, usize),
    #[serde(rename = "f")]
    Fragment(usize),
    #[serde(rename = "l")]
    List(usize),
    /// Takes the fallback and the content.
    #[serde(rename = "s")]
    Suspense(Option<String>),
    #[serde(rename = "p")]
    Passed(usize),
    /// Takes a value: what a promise gives.
    #[serde(rename = "d")]
    Data,
    // These make the value of a prop.
    #[serde(rename = "N")]
    Null,
    #[serde(rename = "U")]
    Undefined,
    #[serde(rename = "B")]
    Bool(bool),
    #[serde(rename = "I")]
    Int(i64),
    #[serde(rename = "F")]
    Float(u64),
    #[serde(rename = "S")]
    String(String),
    #[serde(rename = "X")]
    Action(String),
    #[serde(rename = "A")]
    Array(usize),
    #[serde(rename = "O")]
    Object(usize),
    /// Takes a node.
    #[serde(rename = "E")]
    Node,
    /// Takes a node.
    #[serde(rename = "P")]
    Promise,
    /// Takes a value, and makes a prop with this name.
    #[serde(rename = "=")]
    Prop(String),
}

fn write(node: &Node, steps: &mut Vec<Step>) -> Result<()> {
    let step = match node {
        Node::Empty => Step::Empty,
        Node::Text(text) => Step::Text(text.to_string()),
        Node::Number(number) => Step::Number(number.to_bits()),
        Node::Element(element) => {
            let props = write_props(&element.props, steps)?;
            write_all(&element.children, steps)?;
            let (key, children) = (element.key.clone(), element.children.len());
            match &element.kind {
                ElementType::Host(tag) => Step::Host(tag.to_string(), key, props, children),
                ElementType::Client(ClientReference { id, export }) => {
                    Step::Client(id.to_string(), export.to_string(), key, props, children)
                }
            }
        }
        Node::Fragment(nodes) => {
            write_all(nodes, steps)?;
            Step::Fragment(nodes.len())
        }
        Node::List(nodes) => {
            write_all(nodes, steps)?;
            Step::List(nodes.len())
        }
        Node::Suspense(boundary) => {
            write(&boundary.fallback, steps)?;
            write(&boundary.content, steps)?;
            Step::Suspense(boundary.key.clone())
        }
        Node::Passed(number) => Step::Passed(*number),
        Node::Data(value) => {
            write_value(value, steps)?;
            Step::Data
        }
        Node::Lazy(_) => return Err(laravel::Error::msg("a slow part was not awaited")),
    };
    steps.push(step);
    Ok(())
}

fn write_all(nodes: &[Node], steps: &mut Vec<Step>) -> Result<()> {
    nodes.iter().try_for_each(|node| write(node, steps))
}

fn write_props(props: &Props, steps: &mut Vec<Step>) -> Result<usize> {
    for (name, value) in props.iter() {
        write_value(value, steps)?;
        steps.push(Step::Prop(name.to_owned()));
    }
    Ok(props.len())
}

fn write_value(value: &Value, steps: &mut Vec<Step>) -> Result<()> {
    let step = match value {
        Value::Null => Step::Null,
        Value::Undefined => Step::Undefined,
        Value::Bool(value) => Step::Bool(*value),
        Value::Int(value) => Step::Int(*value),
        Value::Float(value) => Step::Float(value.to_bits()),
        Value::String(text) => match actions::row_in(text) {
            Some(row) => Step::Action(row.to_owned()),
            None => Step::String(text.clone()),
        },
        Value::Array(items) => {
            for item in items {
                write_value(item, steps)?;
            }
            Step::Array(items.len())
        }
        Value::Object(props) => Step::Object(write_props(props, steps)?),
        Value::Node(node) => {
            write(node, steps)?;
            Step::Node
        }
        Value::Promise(node) => {
            write(node, steps)?;
            Step::Promise
        }
    };
    steps.push(step);
    Ok(())
}

/// What the steps have made, and no later step has taken yet.
#[derive(Default)]
struct Made {
    nodes: Vec<Node>,
    values: Vec<Value>,
    props: Vec<(String, Value)>,
}

fn last<T>(made: &mut Vec<T>, count: usize) -> Option<Vec<T>> {
    Some(made.split_off(made.len().checked_sub(count)?))
}

/// `None` when these are not the steps of one tree.
fn read(steps: Vec<Step>) -> Option<Node> {
    let mut made = Made::default();
    for step in steps {
        made.step(step)?;
    }
    let node = made.nodes.pop()?;
    let rest = made.nodes.len() + made.values.len() + made.props.len();
    (rest == 0).then_some(node)
}

impl Made {
    fn element(
        &mut self,
        kind: ElementType,
        key: Option<String>,
        props: usize,
        children: usize,
    ) -> Option<Node> {
        Some(Node::Element(Box::new(Element {
            kind,
            key,
            props: Props::from_entries(last(&mut self.props, props)?),
            children: last(&mut self.nodes, children)?,
        })))
    }

    fn step(&mut self, step: Step) -> Option<()> {
        let node = match step {
            Step::Empty => Node::Empty,
            Step::Text(text) => Node::Text(text.into()),
            Step::Number(bits) => Node::Number(f64::from_bits(bits)),
            Step::Host(tag, key, props, children) => {
                self.element(ElementType::Host(tag.into()), key, props, children)?
            }
            Step::Client(id, export, key, props, children) => {
                let reference = ClientReference {
                    id: id.into(),
                    export: export.into(),
                };
                self.element(ElementType::Client(reference), key, props, children)?
            }
            Step::Fragment(count) => Node::Fragment(last(&mut self.nodes, count)?),
            Step::List(count) => Node::List(last(&mut self.nodes, count)?),
            Step::Suspense(key) => {
                let content = self.nodes.pop()?;
                let fallback = self.nodes.pop()?;
                Node::Suspense(Box::new(SuspenseNode {
                    key,
                    fallback,
                    content,
                }))
            }
            Step::Passed(number) => Node::Passed(number),
            Step::Data => Node::Data(Box::new(self.values.pop()?)),
            Step::Prop(name) => {
                self.props.push((name, self.values.pop()?));
                return Some(());
            }
            value => {
                let value = self.value(value)?;
                self.values.push(value);
                return Some(());
            }
        };
        self.nodes.push(node);
        Some(())
    }

    fn value(&mut self, step: Step) -> Option<Value> {
        Some(match step {
            Step::Null => Value::Null,
            Step::Undefined => Value::Undefined,
            Step::Bool(value) => Value::Bool(value),
            Step::Int(value) => Value::Int(value),
            Step::Float(bits) => Value::Float(f64::from_bits(bits)),
            Step::String(text) => Value::String(text),
            Step::Action(row) => Value::String(actions::mark(&row)),
            Step::Array(count) => Value::Array(last(&mut self.values, count)?),
            Step::Object(count) => {
                Value::Object(Props::from_entries(last(&mut self.props, count)?))
            }
            Step::Node => Value::Node(self.nodes.pop()?),
            Step::Promise => Value::Promise(Box::new(self.nodes.pop()?)),
            _ => return None,
        })
    }
}
