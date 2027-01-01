//! What each client component accepts, according to its `.tsx` file. Reads
//! `client-props.json`, which `js/src/props/reader.ts` writes.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::Deserialize;

const CHECK: &str = "::inertia_rsc::props";
const SHAPES: &str = "::inertia_rsc::shapes";
const VALUE: &str = "::inertia_rsc::rust_rsc::Value";
const PROPS: &str = "::inertia_rsc::rust_rsc::Props";
const FORMAT: u32 = 1;

/// The client components that an `.rsx` file can use.
#[derive(Debug, Default, Deserialize)]
pub struct Manifest {
    format: u32,
    /// Identifies the components and their props.
    pub(crate) build: String,
    /// The hash of every file it was read from, by its path from the folder that
    /// this file is in.
    inputs: BTreeMap<String, String>,
    pub(crate) components: BTreeMap<String, Component>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Component {
    pub props: Vec<Prop>,
    /// Why it cannot be used in an `.rsx` file.
    pub error: Option<String>,
    /// TypeScript finds this error in its file, so its props are not checked.
    pub unchecked: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Prop {
    pub name: String,
    pub optional: bool,
    #[serde(rename = "type")]
    pub ty: Ty,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum Ty {
    String,
    Number,
    Boolean,
    /// `ReactNode`.
    Node,
    /// The browser's `FormData`, as an argument of a function.
    Form,
    /// `boolean | 'shell'`, only of the built-in `<Link>`.
    Prefetch,
    /// Not checked, except that it can be sent.
    Json,
    /// One of a fixed set of texts, such as `'info' | 'warning'`.
    Strings {
        values: Vec<String>,
    },
    Array {
        item: Box<Ty>,
    },
    Nullable {
        inner: Box<Ty>,
    },
    Object {
        name: String,
        fields: Vec<Prop>,
    },
    Function {
        params: Vec<Ty>,
        result: Option<Box<Ty>>,
    },
    /// Of a prop itself, never of something in it.
    Promise {
        value: Box<Ty>,
    },
    /// Cannot be sent to the browser, for example a `Date`.
    Unsupported {
        reason: String,
    },
}

/// The client components that the npm package has itself: `js/src/link.tsx`,
/// `head.tsx` and `form.tsx`.
const BUILT_IN: &str = r#"{"Head": {"props": [
    {"name": "children", "optional": false, "type": {"kind": "node"}}
]}, "Form": {"props": [
    {"name": "action", "optional": false, "type": {"kind": "string"}},
    {"name": "children", "optional": true, "type": {"kind": "node"}},
    {"name": "replace", "optional": true, "type": {"kind": "boolean"}},
    {"name": "preserveScroll", "optional": true, "type": {"kind": "boolean"}},
    {"name": "preserveState", "optional": true, "type": {"kind": "boolean"}},
    {"name": "className", "optional": true, "type": {"kind": "string"}},
    {"name": "id", "optional": true, "type": {"kind": "string"}},
    {"name": "role", "optional": true, "type": {"kind": "string"}},
    {"name": "style", "optional": true, "type": {"kind": "json"}},
    {"name": "aria-label", "optional": true, "type": {"kind": "string"}}
]}, "Link": {"props": [
    {"name": "href", "optional": false, "type": {"kind": "string"}},
    {"name": "children", "optional": true, "type": {"kind": "node"}},
    {"name": "prefetch", "optional": true, "type": {"kind": "prefetch"}},
    {"name": "cacheFor", "optional": true, "type": {"kind": "string"}},
    {"name": "replace", "optional": true, "type": {"kind": "boolean"}},
    {"name": "preserveScroll", "optional": true, "type": {"kind": "boolean"}},
    {"name": "preserveState", "optional": true, "type": {"kind": "boolean"}},
    {"name": "viewTransition", "optional": true, "type": {"kind": "boolean"}},
    {"name": "transitionTypes", "optional": true, "type": {"kind": "array", "item": {"kind": "string"}}},
    {"name": "into", "optional": true, "type": {"kind": "string"}},
    {"name": "whenVisible", "optional": true, "type": {"kind": "boolean"}},
    {"name": "className", "optional": true, "type": {"kind": "string"}},
    {"name": "id", "optional": true, "type": {"kind": "string"}},
    {"name": "title", "optional": true, "type": {"kind": "string"}},
    {"name": "target", "optional": true, "type": {"kind": "string"}},
    {"name": "rel", "optional": true, "type": {"kind": "string"}},
    {"name": "style", "optional": true, "type": {"kind": "json"}},
    {"name": "aria-label", "optional": true, "type": {"kind": "string"}},
    {"name": "aria-current", "optional": true, "type": {"kind": "string"}}
]}, "Image": {"props": [
    {"name": "src", "optional": false, "type": {"kind": "string"}},
    {"name": "alt", "optional": false, "type": {"kind": "string"}},
    {"name": "width", "optional": true, "type": {"kind": "number"}},
    {"name": "height", "optional": true, "type": {"kind": "number"}},
    {"name": "fill", "optional": true, "type": {"kind": "boolean"}},
    {"name": "sizes", "optional": true, "type": {"kind": "string"}},
    {"name": "quality", "optional": true, "type": {"kind": "number"}},
    {"name": "preload", "optional": true, "type": {"kind": "boolean"}},
    {"name": "loading", "optional": true, "type": {"kind": "strings", "values": ["lazy", "eager"]}},
    {"name": "placeholder", "optional": true, "type": {"kind": "strings", "values": ["empty", "blur"]}},
    {"name": "blurDataURL", "optional": true, "type": {"kind": "string"}},
    {"name": "unoptimized", "optional": true, "type": {"kind": "boolean"}},
    {"name": "className", "optional": true, "type": {"kind": "string"}},
    {"name": "id", "optional": true, "type": {"kind": "string"}},
    {"name": "title", "optional": true, "type": {"kind": "string"}},
    {"name": "style", "optional": true, "type": {"kind": "json"}}
]}, "Slot": {"props": [
    {"name": "name", "optional": false, "type": {"kind": "string"}},
    {"name": "children", "optional": true, "type": {"kind": "node"}}
]}, "Script": {"props": [
    {"name": "src", "optional": true, "type": {"kind": "string"}},
    {"name": "id", "optional": true, "type": {"kind": "string"}},
    {"name": "strategy", "optional": true, "type": {"kind": "strings", "values": ["beforeInteractive", "afterInteractive", "lazyOnload"]}},
    {"name": "type", "optional": true, "type": {"kind": "string"}},
    {"name": "integrity", "optional": true, "type": {"kind": "string"}},
    {"name": "crossOrigin", "optional": true, "type": {"kind": "string"}},
    {"name": "children", "optional": true, "type": {"kind": "node"}}
]}}"#;

pub(crate) const BUILT_IN_NAMES: [&str; 6] = ["Link", "Head", "Form", "Image", "Slot", "Script"];

pub(crate) fn built_in(name: &str) -> Option<&'static Component> {
    static COMPONENTS: LazyLock<BTreeMap<String, Component>> =
        LazyLock::new(|| serde_json::from_str(BUILT_IN).expect("BUILT_IN has components"));
    COMPONENTS.get(name)
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        let manifest: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if manifest.format != FORMAT {
            let found = manifest.format;
            return Err(format!("it has format {found}, but the crate inertia-rsc-build reads format {FORMAT}. Use the same version of the crate and the npm package"));
        }
        Ok(manifest)
    }

    /// Every file it was read from.
    pub(crate) fn inputs<'a>(&'a self, folder: &'a Path) -> impl Iterator<Item = PathBuf> + 'a {
        self.inputs.keys().map(|path| folder.join(path))
    }

    /// Why it does not describe the `.tsx` files as they are now, if so.
    pub(crate) fn stale(&self, folder: &Path, client_files: &[String]) -> Option<String> {
        for (path, hash) in &self.inputs {
            match fs::read(folder.join(path)) {
                Ok(bytes) if &file_hash(&bytes) == hash => {}
                Ok(_) => return Some(format!("{path} has changed")),
                Err(_) => return Some(format!("{path} is gone")),
            }
        }
        let new = client_files
            .iter()
            .find(|file| !self.inputs.contains_key(*file));
        new.map(|file| format!("{file} is new"))
    }

    /// `mod client` for the end of each compiled file: a struct for every object
    /// that a component takes, to write one by hand, and a function per field
    /// that checks it. The compiler's message shows the names of both.
    pub(crate) fn objects(&self) -> String {
        let mut objects = BTreeMap::new();
        for prop in self.components.values().flat_map(|c| &c.props) {
            prop.ty.objects(&mut objects);
        }
        if objects.is_empty() {
            return String::new();
        }
        let (mut structs, mut checks) = (String::new(), String::new());
        for (name, fields) in objects {
            let letters: Vec<_> = (0..fields.len()).map(|at| format!("F{at}")).collect();
            let members: Vec<_> = fields
                .iter()
                .zip(&letters)
                .map(|(field, letter)| format!("pub {}: {letter}", rust_name(&field.name)))
                .collect();
            structs.push_str(&format!(
                "    pub struct {name}<{}> {{ {} }}\n",
                letters.join(", "),
                members.join(", ")
            ));
            checks.push_str(&format!("        pub mod {name} {{\n"));
            for field in fields.iter().filter(|field| !field.ty.has_object()) {
                let rust = rust_name(&field.name);
                let (inner, none) = field.absent();
                let marker = inner.marker();
                let compare = |fits: &str| {
                    let texts = inner.texts();
                    texts.map_or(String::new(), |texts| {
                        format!(
                            "const {{ {} }}; ",
                            knows(
                                &format!("`{}` of `{name}`: ", field.name),
                                &format!("<T as {CHECK}::{fits}>::TEXTS"),
                                texts
                            )
                        )
                    })
                };
                checks.push_str(&match none {
                    Some(none) => format!("            pub fn {rust}<K, T: {CHECK}::MaybeAccepts<{marker}, K>>(value: T) -> {VALUE} {{ {}value.into_value_or({VALUE}::{none}) }}\n", compare(&format!("MaybeAccepts<{marker}, K>"))),
                    None => format!("            pub fn {rust}<T: {CHECK}::Accepts<{marker}>>(value: T) -> {VALUE} {{ {}value.into_value() }}\n", compare(&format!("Accepts<{marker}>"))),
                });
            }
            checks.push_str("        }\n");
        }
        format!("\n#[allow(dead_code, non_snake_case)]\npub mod client {{\n    pub mod field {{\n{checks}    }}\n{structs}}}\n")
    }
}

/// A call for a constant: does the component know each of `sent`? `place` is where the error says it is.
pub(crate) fn knows(place: &str, sent: &str, texts: &[String]) -> String {
    format!("{SHAPES}::knows({place:?}, {sent}, &{texts:?})")
}

impl Prop {
    /// Its type without `null`, and what an absent value becomes: for `prop?: T`
    /// and `T | null`, which take the plain value or an `Option` of it.
    pub(crate) fn absent(&self) -> (&Ty, Option<&'static str>) {
        match &self.ty {
            // Any value, an `Option` too.
            Ty::Json => (&self.ty, None),
            Ty::Nullable { inner } if matches!(**inner, Ty::Json) => (inner, None),
            Ty::Nullable { inner } => (inner, Some("Null")),
            ty => (ty, self.optional.then_some("Undefined")),
        }
    }

    pub(crate) fn describe(&self) -> String {
        let optional = if self.optional { "?" } else { "" };
        format!("{}{optional}: {}", self.name, self.ty.describe())
    }
}

impl Ty {
    pub(crate) fn has_object(&self) -> bool {
        match self {
            Ty::Object { .. } => true,
            Ty::Array { item: inner } | Ty::Nullable { inner } => inner.has_object(),
            _ => false,
        }
    }

    /// Is it an element, or a list of them?
    pub(crate) fn has_node(&self) -> bool {
        match self {
            Ty::Node => true,
            Ty::Array { item: inner } | Ty::Nullable { inner } => inner.has_node(),
            _ => false,
        }
    }

    /// The only texts allowed, also for a list of texts.
    pub(crate) fn texts(&self) -> Option<&[String]> {
        match self {
            Ty::Strings { values } => Some(values),
            Ty::Array { item: inner } | Ty::Nullable { inner } => inner.texts(),
            _ => None,
        }
    }

    fn objects<'a>(&'a self, found: &mut BTreeMap<&'a str, &'a [Prop]>) {
        match self {
            Ty::Array { item: inner } | Ty::Nullable { inner } | Ty::Promise { value: inner } => {
                inner.objects(found);
            }
            Ty::Object { name, fields } => {
                found.insert(name, fields);
                fields.iter().for_each(|field| field.ty.objects(found));
            }
            _ => {}
        }
    }

    /// The Rust stand-in for this type, in `crates/inertia-rsc/src/props.rs`.
    pub(crate) fn marker(&self) -> String {
        match self {
            Ty::String | Ty::Strings { .. } => format!("{CHECK}::ts::string"),
            Ty::Number => format!("{CHECK}::ts::number"),
            Ty::Boolean => format!("{CHECK}::ts::boolean"),
            Ty::Prefetch => format!("{CHECK}::ts::prefetch"),
            Ty::Node => format!("{CHECK}::ts::ReactNode"),
            Ty::Form => format!("{CHECK}::ts::FormData"),
            // An object is copied, and the value of a promise is checked on its own.
            Ty::Json | Ty::Object { .. } | Ty::Promise { .. } | Ty::Unsupported { .. } => {
                format!("{CHECK}::ts::any")
            }
            Ty::Array { item } => format!("{CHECK}::ts::Array<{}>", item.marker()),
            Ty::Nullable { inner } => format!("{CHECK}::ts::Nullable<{}>", inner.marker()),
            Ty::Function { params, result } => {
                // An action takes no more than six.
                let shaped = |ty: &Ty, name: String| match ty.has_shape() {
                    true => format!("{CHECK}::ts::Shaped<{name}>"),
                    false => ty.marker(),
                };
                let params: String = params
                    .iter()
                    .take(6)
                    .enumerate()
                    .map(|(at, ty)| shaped(ty, format!("__Argument{at}")) + ", ")
                    .collect();
                let result = result.as_ref().map_or(format!("{CHECK}::ts::any"), |ty| {
                    shaped(ty, "__Answer".into())
                });
                format!("{CHECK}::ts::Function<({params}), {result}>")
            }
        }
    }

    /// An object or fixed texts, which an action's own type is compared with.
    fn has_shape(&self) -> bool {
        match self {
            Ty::Object { .. } | Ty::Strings { .. } => true,
            Ty::Array { item: inner } | Ty::Nullable { inner } => inner.has_shape(),
            _ => false,
        }
    }

    /// The types that [`Ty::marker`] of a function names.
    pub(crate) fn declarations(&self) -> String {
        let Ty::Function { params, result } = self else {
            return String::new();
        };
        let params = params.iter().take(6).enumerate();
        params
            .map(|(at, ty)| (format!("__Argument{at}"), ty))
            .chain(result.iter().map(|ty| ("__Answer".into(), &**ty)))
            .filter(|(_, ty)| ty.has_shape())
            .map(|(name, ty)| {
                let shape = ty.shape();
                format!("struct {name}; impl {SHAPES}::Declared for {name} {{ const SHAPE: {SHAPES}::Shape = {shape}; }} ")
            })
            .collect()
    }

    /// The value of `crates/inertia-rsc/src/shapes.rs` for this type.
    fn shape(&self) -> String {
        let shape = match self {
            Ty::String => "String".into(),
            Ty::Number => "Number".into(),
            Ty::Boolean => "Boolean".into(),
            Ty::Form => "Form".into(),
            Ty::Strings { values } => format!("Strings(&{values:?})"),
            Ty::Array { item } => format!("Array(&{})", item.shape()),
            Ty::Nullable { inner } => format!("Nullable(&{})", inner.shape()),
            Ty::Object { name, fields } => {
                let fields: String = fields
                    .iter()
                    .map(|Prop { name, optional, ty }| {
                        let (always, shape) = (!optional, ty.shape());
                        format!("{SHAPES}::Field {{ name: {name:?}, shape: {shape}, needed: {always}, always: {always} }}, ")
                    })
                    .collect();
                format!("Object({name:?}, &[{fields}])")
            }
            _ => "Any".into(),
        };
        format!("{SHAPES}::Shape::{shape}")
    }

    pub(crate) fn describe(&self) -> String {
        match self {
            Ty::String => "string".into(),
            Ty::Number => "number".into(),
            Ty::Boolean => "boolean".into(),
            Ty::Prefetch => "boolean | \"shell\"".into(),
            Ty::Json => "any".into(),
            Ty::Node => "ReactNode".into(),
            Ty::Form => "FormData".into(),
            Ty::Strings { values } => {
                let values: Vec<_> = values.iter().map(|value| format!("{value:?}")).collect();
                values.join(" | ")
            }
            Ty::Array { item } => format!("{}[]", item.describe()),
            Ty::Nullable { inner } => format!("{} | null", inner.describe()),
            Ty::Object { name, .. } => name.clone(),
            Ty::Function { .. } => "a function".into(),
            Ty::Promise { value } => format!("Promise<{}>", value.describe()),
            Ty::Unsupported { reason } => reason.clone(),
        }
    }

    /// Rust code that checks the variable `__p0` and makes a value of it: what a promise gave.
    pub(crate) fn convert(&self) -> String {
        let (inner, none) = match self {
            Ty::Nullable { inner } if !matches!(**inner, Ty::Json) => (&**inner, Some("Null")),
            Ty::Nullable { inner } => (&**inner, None),
            ty => (ty, None),
        };
        if matches!(inner, Ty::Node) {
            return format!("{VALUE}::from(::inertia_rsc::child!(__p0))");
        }
        let value = if inner.has_object() {
            format!(
                "match &__p0 {{ __p1 => {} }}",
                inner.copy_maybe("__p1", none, 2)
            )
        } else {
            let marker = inner.marker();
            match none {
                Some(none) => format!("{CHECK}::maybe::<{marker}, _, _>(__p0, {VALUE}::{none})"),
                None => format!("{CHECK}::required::<{marker}, _>(__p0)"),
            }
        };
        match inner.texts() {
            Some(texts) if !inner.has_object() => format!("{CHECK}::one_of({value}, &{texts:?})"),
            _ => value,
        }
    }

    /// Rust code that copies the object, or the list of objects, behind the
    /// reference `place`, one field at a time. Each field is read by name, so
    /// any struct that has them can be passed. What the `.tsx` file does not
    /// declare is never read, and so never sent.
    pub(crate) fn copy(&self, place: &str, depth: usize) -> String {
        let next = format!("__p{depth}");
        match self {
            Ty::Object { name, fields } => {
                let mut code = format!("{VALUE}::Object({PROPS}::new()");
                for field in fields {
                    let rust = rust_name(&field.name);
                    let from = format!("{place}.{rust}");
                    let (inner, none) = field.absent();
                    let value = if inner.has_object() {
                        let copy = inner.copy_maybe(&next, none, depth + 1);
                        format!("{{ let {next} = &{from}; {copy} }}")
                    } else if matches!(inner, Ty::Json) {
                        format!("client::field::{name}::{rust}(&{from})")
                    } else {
                        format!(
                            "client::field::{name}::{rust}(::core::clone::Clone::clone(&{from}))"
                        )
                    };
                    let value = match inner.texts() {
                        Some(texts) => format!("{CHECK}::one_of({value}, &{texts:?})"),
                        None => value,
                    };
                    code.push_str(&format!(".with({:?}, {value})", field.name));
                }
                code + ")"
            }
            Ty::Array { item } => {
                let item = item.copy(&next, depth + 1);
                format!("{VALUE}::Array({place}.iter().map(|{next}| {item}).collect())")
            }
            Ty::Nullable { inner } => inner.copy_maybe(place, Some("Null"), depth),
            _ => unreachable!("only what has an object in it is copied"),
        }
    }

    /// The same for a value that, with `none`, is an `Option`.
    pub(crate) fn copy_maybe(&self, place: &str, none: Option<&str>, depth: usize) -> String {
        let Some(none) = none else {
            return self.copy(place, depth);
        };
        let next = format!("__p{depth}");
        let copy = self.copy(&next, depth + 1);
        format!(
            "match {CHECK}::option({place}) {{ Some({next}) => {copy}, None => {VALUE}::{none} }}"
        )
    }
}

/// The Rust field for a TypeScript one: `postal_code` for `postalCode`.
fn rust_name(name: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do",
        "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in",
        "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
        "return", "static", "struct", "trait", "true", "try", "type", "typeof", "unsafe",
        "unsized", "use", "virtual", "where", "while", "yield",
    ];
    let mut out = String::new();
    let mut lower_before = false;
    for c in name.chars() {
        if c.is_uppercase() && lower_before {
            out.push('_');
        }
        lower_before = c.is_lowercase() || c.is_ascii_digit();
        out.extend(c.to_lowercase());
    }
    if KEYWORDS.contains(&out.as_str()) {
        out.insert_str(0, "r#");
    }
    out
}

/// FNV-1a, as in `reader.ts`. Git may have changed the line endings.
fn file_hash(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (at, byte) in bytes.iter().enumerate() {
        if *byte == b'\r' && bytes.get(at + 1) == Some(&b'\n') {
            continue;
        }
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_the_same_hash_with_other_line_endings() {
        assert_eq!(file_hash(b"a\r\nb\n"), file_hash(b"a\nb\n"));
        // As in js/test/props.test.mjs.
        assert_eq!(file_hash("é\n".as_bytes()), "5feb2d1c1dfb0cb1");
    }

    #[test]
    fn field_names_are_written_as_in_rust() {
        let names = ["postalCode", "id", "type", "line2Text", "URL"];
        let expected = ["postal_code", "id", "r#type", "line2_text", "url"];
        assert_eq!(names.map(rust_name), expected);
    }
}
