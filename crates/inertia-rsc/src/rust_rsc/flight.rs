//! Serialization to React's Flight wire format.
//!
//! The output matches what React's own server (`react-server-dom-webpack`,
//! React 19, production mode) produces, so React's official client decodes it
//! unchanged. Format summary:
//!
//! * The response is a list of rows `ID:PAYLOAD\n`, where `ID` is hexadecimal.
//! * Row `0` is the root model.
//! * An element is `["$", type, key, props]`.
//! * `I[id, chunks, export]` rows import client components; they are referenced as `"$L<row>"`.
//! * `"$Sreact.suspense"` rows define the Suspense symbol, referenced as `"$<row>"`.
//! * Content that is not ready yet is a lazy reference `"$L<row>"`; the row follows later.
//! * A promise is a reference `"$@<row>"`; the row with its value follows later.
//! * `E{...}` rows carry errors for lazy content.
//! * `:N<ms>` and `D{...}` rows, in development only, say when an async component ran.
//! * Strings starting with `$` are escaped as `$$`.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use super::node::{
    ClientReference, Element, ElementType, Lazy, LazyFuture, LazyState, Node, Origin, RenderError,
};
use super::render::{Encoder, RenderOptions};
use super::value::Value;

/// Writes Flight rows. Serializing a node takes the futures out of its lazy
/// parts (see [`FlightWriter::take_pending`]) and leaves their row ids in the
/// tree, so the HTML renderer can walk the same tree afterwards.
pub(crate) struct FlightWriter {
    options: RenderOptions,
    next_id: u32,
    imports: HashMap<ClientReference, u32>,
    suspense_symbol: Option<u32>,
    /// Rows that must be written before the row currently being serialized.
    head: String,
    pending: Vec<(u32, &'static str, LazyFuture)>,
    /// Is there a `<Suspense>` of the app around what is being written?
    inside: bool,
    /// The rows still to come that have one.
    rows_inside: HashSet<u32>,
    times: Times,
    /// What is being written, and what the rows still to come are.
    within: Option<Arc<Place>>,
    places: HashMap<u32, Arc<Place>>,
}

/// A component, and the one that it is in.
struct Place {
    origin: Origin,
    around: Option<Arc<Place>>,
}

/// When async components ran, for React's development client.
#[derive(Default)]
struct Times {
    /// The clock of the rows, which the first one names.
    origin: Option<Instant>,
    /// By row: the type of the component's future.
    running: HashMap<u32, &'static str>,
}

impl Times {
    /// The row that says that a component has started. It is sent at once: the browser draws the
    /// times when it expects nothing more.
    fn start(&mut self, id: u32, future: &'static str) -> String {
        let start = Instant::now();
        self.running.insert(id, future);
        let mut out = String::new();
        if self.origin.is_none() {
            self.origin = Some(start);
            // On the clock that the browser has too.
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let ms = now.unwrap_or_default().as_secs_f64() * 1000.0;
            let _ = writeln!(out, ":N{ms:.3}");
        }
        self.write(&mut out, id, start);
        out
    }

    /// The rows for a component that has ended. They come before its own row.
    fn end(&mut self, id: u32) -> String {
        let mut out = String::new();
        let Some(future) = self.running.remove(&id) else {
            return out;
        };
        // As in Next.js: a cached component has a mark, and takes no time when it is found.
        let env = if crate::use_cache::is_cached(future) {
            "Cache"
        } else {
            "Server"
        };
        let path = crate::use_cache::function_of(future);
        // `List` for `app::List<app::Item>`.
        let path = path.split_once('<').map_or(path, |(path, _)| path);
        let name = path.trim_end_matches("::").rsplit("::").next();
        let name = name.filter(|name| !name.is_empty()).unwrap_or("component");
        let _ = write!(out, "{id:x}:D{{\"name\":");
        write_json_string(&mut out, name);
        let _ = writeln!(out, ",\"env\":\"{env}\",\"key\":null}}");
        self.write(&mut out, id, Instant::now());
        out
    }

    fn write(&self, out: &mut String, id: u32, time: Instant) {
        let since = self.origin.unwrap_or(time);
        let ms = time.saturating_duration_since(since).as_secs_f64() * 1000.0;
        let _ = writeln!(out, "{id:x}:D{{\"time\":{ms:.3}}}");
    }
}

impl FlightWriter {
    pub(crate) fn new(options: RenderOptions) -> Self {
        Self {
            options,
            next_id: 1,
            imports: HashMap::new(),
            suspense_symbol: None,
            head: String::new(),
            pending: Vec::new(),
            inside: false,
            rows_inside: HashSet::new(),
            times: Times::default(),
            within: None,
            places: HashMap::new(),
        }
    }

    pub(crate) fn take_pending(&mut self) -> Vec<(u32, &'static str, LazyFuture)> {
        std::mem::take(&mut self.pending)
    }

    fn alloc(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Serialize a model row, preceded by any import/symbol rows it needs.
    pub(crate) fn row(&mut self, id: u32, node: &mut Node) -> String {
        let mut body = String::new();
        self.inside = self.rows_inside.remove(&id);
        self.write_node(&mut body, node, VALIDATED);
        let mut out = std::mem::take(&mut self.head);
        let _ = write!(out, "{id:x}:");
        out.push_str(&body);
        out.push('\n');
        out
    }

    /// The digest the browser receives for `error`: the error's own digest,
    /// else the one from the `on_error` hook, else a hash of the message.
    /// Calls the hook, so call it once per error.
    pub(crate) fn digest(&self, error: &RenderError) -> String {
        let hook_digest = self.options.on_error.as_ref().and_then(|hook| hook(error));
        error
            .digest
            .clone()
            .or(hook_digest)
            .unwrap_or_else(|| default_digest(&error.message))
    }

    pub(crate) fn error_row(&mut self, id: u32, error: &RenderError, digest: &str) -> String {
        let message = if self.options.dev {
            error.with_place("\n    ")
        } else {
            String::new()
        };
        // `name`, `message`, `stack` and `env` keep React's development client
        // happy; the production client only reads `digest`.
        let mut out = String::new();
        let _ = write!(out, "{id:x}:E{{\"digest\":");
        write_json_string(&mut out, digest);
        out.push_str(",\"name\":\"Error\",\"message\":");
        write_json_string(&mut out, &message);
        out.push_str(",\"stack\":[],\"env\":\"Server\"}\n");
        out
    }

    /// `validated` is React's dev-only flag on an element: `1` when it was
    /// passed as a fixed child (no key needed), `0` when it is an item of a
    /// dynamic list (React warns if it has no key).
    fn write_node(&mut self, out: &mut String, node: &mut Node, validated: u8) {
        match node {
            // `Passed` has been replaced by now.
            Node::Empty | Node::Passed(_) => out.push_str("null"),
            Node::Text(text) => write_flight_string(out, text),
            Node::Number(n) => write_number(out, *n),
            Node::Fragment(children) => self.write_array(out, children, VALIDATED),
            Node::List(items) => self.write_array(out, items, IN_LIST),
            Node::Element(element) => self.write_element(out, element, validated),
            Node::Data(value) => self.write_value(out, value),
            Node::Suspense(boundary) if self.inside && boundary.is_empty_of_client() => {
                if let Node::Element(element) = &mut boundary.content {
                    element.key = boundary.key.clone();
                    self.write_element(out, element, validated);
                }
            }
            Node::Suspense(boundary) => {
                let symbol = self.suspense_symbol();
                out.push_str("[\"$\",");
                let _ = write!(out, "\"${symbol:x}\",");
                write_key(out, boundary.key.as_deref());
                out.push_str(",{\"fallback\":");
                self.write_node(out, &mut boundary.fallback, VALIDATED);
                out.push_str(",\"children\":");
                let inside = self.inside;
                self.inside |= !boundary.is_of_client();
                self.write_node(out, &mut boundary.content, VALIDATED);
                self.inside = inside;
                out.push('}');
                self.write_dev_fields(out, validated);
                out.push(']');
            }
            Node::Lazy(lazy) => {
                let id = self.schedule(lazy);
                if self.inside {
                    self.rows_inside.insert(id);
                }
                let _ = write!(out, "\"$L{id:x}\"");
            }
        }
    }

    /// The row that will have it.
    fn schedule(&mut self, lazy: &mut Lazy) -> u32 {
        let id = match std::mem::replace(&mut lazy.0, LazyState::Scheduled(0)) {
            LazyState::Future(future) => {
                let id = self.alloc();
                self.pending.push((id, lazy.1.name, future));
                // A promise for a client component has no name.
                if self.options.timed && !lazy.1.name.is_empty() {
                    self.head.push_str(&self.times.start(id, lazy.1.name));
                }
                let around = self.within.clone();
                let place = if lazy.1.name.is_empty() {
                    around
                } else {
                    let origin = lazy.1;
                    Some(Arc::new(Place { origin, around }))
                };
                self.places.extend(place.map(|place| (id, place)));
                id
            }
            LazyState::Scheduled(id) => id,
        };
        lazy.0 = LazyState::Scheduled(id);
        id
    }

    fn write_array(&mut self, out: &mut String, nodes: &mut [Node], validated: u8) {
        out.push('[');
        for (i, node) in nodes.iter_mut().enumerate() {
            if i > 0 {
                out.push(',');
            }
            self.write_node(out, node, validated);
        }
        out.push(']');
    }

    /// In dev mode, elements carry `owner`, `stack` and `validated` like the
    /// output of React's development server, so React's development client
    /// doesn't warn about missing keys on fixed children.
    fn write_dev_fields(&self, out: &mut String, validated: u8) {
        if self.options.dev {
            let _ = write!(out, ",null,null,{validated}");
        }
    }

    fn write_element(&mut self, out: &mut String, element: &mut Element, validated: u8) {
        out.push_str("[\"$\",");
        match &element.kind {
            ElementType::Host(tag) => write_flight_string(out, tag),
            ElementType::Client(reference) => {
                if let Some(hook) = &self.options.on_client {
                    hook(&reference.id, element);
                }
                let id = self.import(reference);
                let _ = write!(out, "\"$L{id:x}\"");
            }
        }
        out.push(',');
        write_key(out, element.key.as_deref());
        out.push_str(",{");
        let mut first = true;
        let has_children = !element.children.is_empty();
        for (name, value) in element.props.iter_mut() {
            if has_children && name == "children" {
                continue;
            }
            if !first {
                out.push(',');
            }
            first = false;
            write_json_string(out, name);
            out.push(':');
            self.write_value(out, value);
        }
        if has_children {
            if !first {
                out.push(',');
            }
            out.push_str("\"children\":");
            match element.children.as_mut_slice() {
                [only] => self.write_node(out, only, VALIDATED),
                children => self.write_array(out, children, VALIDATED),
            }
        }
        out.push('}');
        self.write_dev_fields(out, validated);
        out.push(']');
    }

    fn write_value(&mut self, out: &mut String, value: &mut Value) {
        match value {
            Value::Null => out.push_str("null"),
            Value::Undefined => out.push_str("\"$undefined\""),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Int(i) => {
                let _ = write!(out, "{i}");
            }
            Value::Float(f) => write_number(out, *f),
            Value::String(s) => write_flight_string(out, s),
            Value::Array(items) => {
                out.push('[');
                for (i, item) in items.iter_mut().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    self.write_value(out, item);
                }
                out.push(']');
            }
            Value::Object(props) => {
                out.push('{');
                for (i, (name, value)) in props.iter_mut().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_json_string(out, name);
                    out.push(':');
                    self.write_value(out, value);
                }
                out.push('}');
            }
            Value::Node(node) => self.write_node(out, node, VALIDATED),
            Value::Promise(node) => {
                if !matches!(**node, Node::Lazy(_)) {
                    // From the cache: it is there already.
                    let ready = std::mem::replace(&mut **node, Node::Empty);
                    let ready = Box::pin(std::future::ready(Ok(ready)));
                    **node = Node::Lazy(Lazy(LazyState::Future(ready), Origin::default()));
                }
                if let Node::Lazy(lazy) = &mut **node {
                    let id = self.schedule(lazy);
                    let _ = write!(out, "\"$@{id:x}\"");
                }
            }
        }
    }

    fn import(&mut self, reference: &ClientReference) -> u32 {
        if let Some(&id) = self.imports.get(reference) {
            return id;
        }
        let id = self.alloc();
        // The trailing `1` marks the module as async: the browser loads it
        // through a promise, which allows lazy `import()` of client components.
        let _ = write!(self.head, "{id:x}:I[");
        write_json_string(&mut self.head, &reference.id);
        self.head.push_str(",[],");
        write_json_string(&mut self.head, &reference.export);
        self.head.push_str(",1]\n");
        self.imports.insert(reference.clone(), id);
        id
    }

    fn suspense_symbol(&mut self) -> u32 {
        if let Some(id) = self.suspense_symbol {
            return id;
        }
        let id = self.alloc();
        let _ = writeln!(self.head, "{id:x}:\"$Sreact.suspense\"");
        self.suspense_symbol = Some(id);
        id
    }
}

/// Encodes a render as a plain Flight response.
pub(crate) struct FlightEncoder(pub(crate) FlightWriter);

impl Encoder for FlightEncoder {
    fn start(&mut self, mut root: Node) -> String {
        self.0.row(0, &mut root)
    }

    fn resolve(&mut self, id: u32, result: Result<Node, RenderError>) -> String {
        let times = self.0.times.end(id);
        self.0.within = self.0.places.remove(&id);
        let row = match result {
            Ok(mut node) => self.0.row(id, &mut node),
            Err(mut error) => {
                let mut next = self.0.within.as_deref();
                while let Some(Place { origin, around }) = next {
                    error.within.push(origin.to_string());
                    next = around.as_deref();
                }
                let digest = self.0.digest(&error);
                self.0.error_row(id, &error, &digest)
            }
        };
        times + &row
    }

    fn finish(&mut self) -> String {
        String::new()
    }

    fn take_pending(&mut self) -> Vec<(u32, &'static str, LazyFuture)> {
        self.0.take_pending()
    }
}

const VALIDATED: u8 = 1;
const IN_LIST: u8 = 0;

fn write_key(out: &mut String, key: Option<&str>) {
    match key {
        Some(key) => write_json_string(out, key),
        None => out.push_str("null"),
    }
}

/// A string as Flight expects it: JSON, with a leading `$` escaped as `$$`.
fn write_flight_string(out: &mut String, value: &str) {
    out.push_str(if value.starts_with('$') { "\"$" } else { "\"" });
    write_escaped(out, value);
    out.push('"');
}

pub(crate) fn write_json_string(out: &mut String, value: &str) {
    out.push('"');
    write_escaped(out, value);
    out.push('"');
}

/// The same as serde_json, but without a text of its own for each.
fn write_escaped(out: &mut String, value: &str) {
    let mut rest = value;
    // All of these are one byte, so what is around them is still UTF-8.
    let special = |byte: &u8| *byte < b' ' || *byte == b'"' || *byte == b'\\';
    while let Some(at) = rest.as_bytes().iter().position(special) {
        out.push_str(&rest[..at]);
        match rest.as_bytes()[at] {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0x08 => out.push_str("\\b"),
            0x0c => out.push_str("\\f"),
            byte => {
                let _ = write!(out, "\\u{byte:04x}");
            }
        }
        rest = &rest[at + 1..];
    }
    out.push_str(rest);
}

fn write_number(out: &mut String, n: f64) {
    if n.is_nan() {
        out.push_str("\"$NaN\"");
    } else if n.is_infinite() {
        out.push_str(if n > 0.0 {
            "\"$Infinity\""
        } else {
            "\"$-Infinity\""
        });
    } else if n == 0.0 && n.is_sign_negative() {
        out.push_str("\"$-0\"");
    } else if n.fract() == 0.0 && n.abs() < 1e15 {
        let _ = write!(out, "{}", n as i64);
    } else {
        out.push_str(&serde_json::to_string(&n).expect("finite floats serialize"));
    }
}

/// A short, stable id for an error message, so a browser-side digest can be
/// matched with server logs without leaking the message.
fn default_digest(message: &str) -> String {
    // FNV-1a, 32-bit: tiny, stable across Rust versions and platforms.
    let mut hash: u32 = 0x811c_9dc5;
    for byte in message.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_written_as_serde_json_does() {
        let written = |text: &str| {
            let mut out = String::new();
            write_json_string(&mut out, text);
            out
        };
        for c in (0..0x3000)
            .filter_map(char::from_u32)
            .chain(['\u{2028}', '😀'])
        {
            for text in [format!("{c}"), format!("é{c}b{c}{c}"), format!("{c}\"\\")] {
                assert_eq!(written(&text), serde_json::to_string(&text).unwrap());
            }
        }
        let mut out = String::new();
        write_flight_string(&mut out, "$5 \"a\"");
        assert_eq!(out, r#""$$5 \"a\"""#);
    }
}
