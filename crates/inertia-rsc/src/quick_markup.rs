//! While you develop, a change of the markup in an `.rsx` file is on the page before the app is built again. In a debug build each piece of
//! markup is a template, and what only Rust can make are its holes. Vite writes new templates for the same holes into a file, see
//! quick-markup.ts. In a release build there are no templates, and no file is read.
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock, PoisonError, RwLock};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value as Json;

use crate::props::raw_html;
use crate::rust_rsc::{el, fragment, text, IntoNode, Node, Props, Value};

/// Vite sets it for the app that it starts.
static FILE: LazyLock<Option<String>> = LazyLock::new(|| {
    let file = std::env::var("INERTIA_RSC_MARKUP").ok();
    file.filter(|_| cfg!(debug_assertions))
});

/// A page can have thousands of templates. Vite waits longer than this before it tells the browser.
const LOOK_AGAIN: Duration = Duration::from_millis(10);

/// What only Rust can make: a child, or attributes.
pub enum Hole {
    Node(Node),
    Props(Props),
}

impl Hole {
    #[must_use]
    pub fn node(node: impl IntoNode) -> Self {
        Hole::Node(node.into_node())
    }

    #[must_use]
    pub fn props(props: Props) -> Self {
        Hole::Props(props)
    }
}

/// A text, the number of a hole, or `[tag, attributes, children]`. The tag of a fragment is empty. An attribute is `[name, value]` or the number
/// of a hole.
struct Template {
    shape: Json,
    /// Its holes are numbered in their order, and each is there once.
    holes: usize,
}

impl Template {
    fn parse(json: &str) -> Option<Arc<Self>> {
        fn count(shape: &Json) -> usize {
            match shape {
                Json::Number(_) => 1,
                Json::Array(parts) => parts.iter().map(count).sum(),
                _ => 0,
            }
        }
        let shape = serde_json::from_str(json).ok()?;
        let holes = count(&shape);
        Some(Arc::new(Template { shape, holes }))
    }
}

#[derive(Default)]
struct Templates {
    looked: Option<Instant>,
    written: Option<SystemTime>,
    /// By module and number.
    new: HashMap<String, HashMap<usize, Arc<Template>>>,
    version: u64,
}
static TEMPLATES: LazyLock<RwLock<Templates>> = LazyLock::new(RwLock::default);
/// Those of the build, by where their text is in the program.
static BUILT: LazyLock<RwLock<HashMap<usize, Arc<Template>>>> = LazyLock::new(RwLock::default);

fn with<T>(file: &str, read: impl FnOnce(&Templates) -> T) -> T {
    let templates = TEMPLATES.read().unwrap_or_else(PoisonError::into_inner);
    if templates.looked.is_some_and(|at| at.elapsed() < LOOK_AGAIN) {
        return read(&templates);
    }
    drop(templates);
    let mut templates = TEMPLATES.write().unwrap_or_else(PoisonError::into_inner);
    templates.looked = Some(Instant::now());
    let written = std::fs::metadata(file).and_then(|file| file.modified());
    if written.as_ref().ok() != templates.written.as_ref() {
        let content = std::fs::read_to_string(file).unwrap_or_default();
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        templates.version = hasher.finish();
        let new: HashMap<String, HashMap<usize, String>> =
            serde_json::from_str(&content).unwrap_or_default();
        let parsed = new.into_iter().map(|(module, new)| {
            let new = new.into_iter();
            let new = new.filter_map(|(number, json)| Some((number, Template::parse(&json)?)));
            (module, new.collect())
        });
        templates.new = parsed.collect();
        templates.written = written.ok();
    }
    read(&templates)
}

fn built(json: &'static str) -> Arc<Template> {
    let place = json.as_ptr() as usize;
    let known = BUILT.read().unwrap_or_else(PoisonError::into_inner);
    if let Some(template) = known.get(&place) {
        return template.clone();
    }
    drop(known);
    let template = Template::parse(json).expect("the compiler wrote it");
    let mut known = BUILT.write().unwrap_or_else(PoisonError::into_inner);
    known.entry(place).or_insert(template).clone()
}

fn find(module: &str, number: usize, json: &'static str, holes: usize) -> Arc<Template> {
    let new = FILE.as_ref().and_then(|file| {
        with(file, |templates| {
            templates.new.get(module)?.get(&number).cloned()
        })
    });
    new.filter(|new| new.holes == holes)
        .unwrap_or_else(|| built(json))
}

fn draw(shape: &Json, holes: &mut impl Iterator<Item = Hole>) -> Node {
    match shape {
        Json::String(value) => text(value),
        Json::Array(parts) => {
            let [Json::String(tag), Json::Array(attributes), children] = parts.as_slice() else {
                unreachable!("the compiler wrote it");
            };
            let props = attributes.iter().fold(Props::new(), |props, attribute| {
                let Some([Json::String(name), value]) = attribute.as_array().map(Vec::as_slice)
                else {
                    return match holes.next() {
                        Some(Hole::Props(more)) => props.with_all(more),
                        _ => props,
                    };
                };
                props.with(name, value_of(name, value))
            });
            let children = draw_all(children, holes);
            if tag.is_empty() {
                fragment(children)
            } else {
                el(tag, props, children)
            }
        }
        _ => match holes.next() {
            Some(Hole::Node(node)) => node,
            _ => Node::Empty,
        },
    }
}

fn value_of(name: &str, value: &Json) -> Value {
    match value {
        Json::String(html) if name == "dangerouslySetInnerHTML" => raw_html(html),
        Json::String(value) => Value::String(value.clone()),
        _ => Value::Bool(true),
    }
}

fn draw_all(shapes: &Json, holes: &mut impl Iterator<Item = Hole>) -> Vec<Node> {
    let shapes = shapes.as_array().into_iter().flatten();
    shapes.map(|shape| draw(shape, holes)).collect()
}

/// `module`: also what its code was without the templates, so that their numbers and holes mean the same.
#[must_use]
pub fn quick_markup<const N: usize>(
    module: &str,
    number: usize,
    json: &'static str,
    holes: [Hole; N],
) -> Node {
    draw(&find(module, number, json, N).shape, &mut holes.into_iter())
}

/// The children of a component. Not one node: a component can want a text.
#[must_use]
pub fn quick_list<const N: usize>(
    module: &str,
    number: usize,
    json: &'static str,
    holes: [Hole; N],
) -> Vec<Node> {
    draw_all(&find(module, number, json, N).shape, &mut holes.into_iter())
}

/// Another one when the markup has changed. What is cached has the old one.
pub(crate) fn version() -> u64 {
    let file = FILE.as_ref();
    file.map_or(0, |file| with(file, |templates| templates.version))
}
