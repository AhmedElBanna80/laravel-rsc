//! PROTOTYPE. Reads `client-props.json` (written by tools/extract-props.mjs):
//! what each client component accepts, according to its `.tsx` file.

use std::collections::BTreeMap;
use std::path::Path;
use std::{fs, io};

use serde_json::Value as Json;

const CHECK: &str = "::rsc_props";

#[derive(Default)]
pub struct Manifest {
    /// Project-relative path of every file the description was read from, with its hash.
    pub inputs: BTreeMap<String, String>,
    pub components: BTreeMap<String, Component>,
}

pub struct Component {
    pub props: Vec<Prop>,
    /// Why the component could not be read at all.
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Prop {
    pub name: String,
    pub optional: bool,
    pub ty: Ty,
}

#[derive(Clone)]
pub enum Ty {
    String,
    Number,
    Boolean,
    Json,
    Node,
    /// One of a fixed set of texts, such as `'info' | 'warning'`.
    Strings(Vec<String>),
    Array(Box<Ty>),
    Nullable(Box<Ty>),
    Object { name: String, fields: Vec<Prop> },
    /// Cannot be sent from the server, for example a function.
    Unsupported { reason: String },
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Manifest, String> {
        let json: Json = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut manifest = Manifest::default();
        for (path, hash) in json["inputs"].as_object().ok_or("no `inputs`")? {
            manifest.inputs.insert(path.clone(), hash.as_str().unwrap_or_default().to_string());
        }
        for (name, component) in json["components"].as_object().ok_or("no `components`")? {
            let props = component["props"].as_array().map(|props| props.iter().map(prop).collect()).unwrap_or_default();
            let error = component["error"].as_str().map(str::to_string);
            manifest.components.insert(name.clone(), Component { props, error });
        }
        Ok(manifest)
    }

    /// Fails when a file the description was read from has changed since, or
    /// when a client component file is not described at all.
    pub fn check_fresh(&self, root: &Path, client_files: &[String]) -> io::Result<()> {
        let stale = |what: String| {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("client-props.json is out of date: {what}. Run `npm run props` to update it."),
            ))
        };
        for (path, hash) in &self.inputs {
            match fs::read(root.join(path)) {
                Ok(bytes) if &fnv1a64(&bytes) == hash => {}
                Ok(_) => return stale(format!("{path} has changed")),
                Err(_) => return stale(format!("{path} no longer exists")),
            }
        }
        for file in client_files {
            if !self.inputs.contains_key(file) {
                return stale(format!("{file} is new"));
            }
        }
        Ok(())
    }

    /// Rust types for every object-shaped prop, appended to each compiled file
    /// as `mod client`. `client::Name { field: value, .. }` builds one, and the
    /// Rust compiler checks each field.
    pub fn object_types(&self) -> String {
        let mut objects = BTreeMap::new();
        for component in self.components.values() {
            for prop in &component.props {
                collect_objects(&prop.ty, &mut objects);
            }
        }
        if objects.is_empty() {
            return String::new();
        }
        let mut markers = String::new();
        let mut structs = String::new();
        // EXPERIMENT (struct copy): one checking function per field, named after
        // the object and the field, so the Rust compiler's error names both.
        let mut checks = String::new();
        for (name, fields) in &objects {
            checks.push_str(&format!("\n        pub mod {name} {{"));
            for f in fields.iter().filter(|f| !f.ty.has_object()) {
                let rust = ident(&snake(&f.name));
                let (inner, nullable) = match &f.ty {
                    Ty::Nullable(inner) => (&**inner, true),
                    other => (other, false),
                };
                let marker = inner.marker("super::super::ts::");
                if (f.optional || nullable) && !matches!(inner, Ty::Json) {
                    let none = if nullable { "Null" } else { "Undefined" };
                    checks.push_str(&format!(" pub fn {rust}<K, T: {CHECK}::MaybeAccepts<{marker}, K>>(value: T) -> {VALUE} {{ {CHECK}::MaybeAccepts::<{marker}, K>::into_value_or(value, {VALUE}::{none}) }}"));
                } else {
                    checks.push_str(&format!(" pub fn {rust}<T: {CHECK}::Accepts<{marker}>>(value: T) -> {VALUE} {{ {CHECK}::Accepts::<{marker}>::into_value(value) }}"));
                }
            }
            checks.push_str(" }");
        }
        for (name, fields) in &objects {
            markers.push_str(&format!("pub struct {name}; "));
            let generics: Vec<String> = (0..fields.len()).map(|i| format!("F{i}")).collect();
            let list = generics.join(", ");
            let members: Vec<String> = fields.iter().zip(&generics).map(|(f, g)| format!("pub {}: {g}", ident(&snake(&f.name)))).collect();
            let field_marker = |f: &Prop| match f.optional {
                true => format!("{CHECK}::ts::Optional<{}>", f.ty.marker("ts::")),
                false => f.ty.marker("ts::"),
            };
            let bounds: Vec<String> = fields.iter().zip(&generics).map(|(f, g)| format!("{g}: {CHECK}::Accepts<{}>", field_marker(f))).collect();
            let entries: Vec<String> = fields
                .iter()
                .map(|f| format!(".with({:?}, {CHECK}::Accepts::<{}>::into_value(self.{}))", f.name, field_marker(f), ident(&snake(&f.name))))
                .collect();
            structs.push_str(&format!(
                "\n    pub struct {name}<{list}> {{ {} }}\n    impl<{}> {CHECK}::Accepts<ts::{name}> for {name}<{list}> {{\n        fn into_value(self) -> {CHECK}::rust_rsc::Value {{ {CHECK}::rust_rsc::Value::Object({CHECK}::rust_rsc::Props::new(){}) }}\n    }}",
                members.join(", "),
                bounds.join(", "),
                entries.join(""),
            ));
        }
        format!(
            "\n// Generated from client-props.json: the object shapes client components accept.\n#[allow(dead_code, non_camel_case_types, non_snake_case)]\npub mod client {{\n    pub mod ts {{ {markers}}}\n    pub mod field {{{checks}\n    }}{structs}\n}}\n"
        )
    }
}

const VALUE: &str = "::rsc_props::rust_rsc::Value";
const PROPS: &str = "::rsc_props::rust_rsc::Props";

/// EXPERIMENT (struct copy). Rust code that copies the value behind the
/// reference `var` into what the browser receives, one field at a time. Each
/// field is read by name, so any Rust struct with those fields can be passed,
/// and each is checked against its TypeScript type. Fields the `.tsx` file does
/// not declare are never read, so they are never sent.
pub fn copy_expr(ty: &Ty, var: &str, depth: usize) -> String {
    let next = format!("__p{depth}");
    match ty {
        Ty::Object { name, fields } => {
            let mut code = format!("{VALUE}::Object({PROPS}::new()");
            for f in fields {
                let rust = ident(&snake(&f.name));
                let place = format!("{var}.{rust}");
                let (inner, nullable) = match &f.ty {
                    Ty::Nullable(inner) => (&**inner, true),
                    other => (other, false),
                };
                let value = if inner.has_object() {
                    let body = if f.optional || nullable {
                        maybe_expr(inner, &next, if nullable { "Null" } else { "Undefined" }, depth + 1)
                    } else {
                        copy_expr(inner, &next, depth + 1)
                    };
                    format!("{{ let {next} = &{place}; {body} }}")
                } else if matches!(inner, Ty::Json) {
                    format!("client::field::{name}::{rust}(&{place})")
                } else {
                    format!("client::field::{name}::{rust}(::core::clone::Clone::clone(&{place}))")
                };
                code.push_str(&format!(".with({:?}, {value})", f.name));
            }
            code + ")"
        }
        Ty::Array(item) => format!("{VALUE}::Array({var}.iter().map(|{next}| {}).collect())", copy_expr(item, &next, depth + 1)),
        Ty::Nullable(inner) => maybe_expr(inner, var, "Null", depth),
        _ => unreachable!("copy_expr is only used for types that contain an object"),
    }
}

/// The same, for a value that may be absent: it must be written as an `Option`.
pub fn maybe_expr(inner: &Ty, var: &str, none: &str, depth: usize) -> String {
    let next = format!("__p{depth}");
    format!("match {CHECK}::option_ref({var}) {{ Some({next}) => {}, None => {VALUE}::{none} }}", copy_expr(inner, &next, depth + 1))
}

/// `postalCode` in TypeScript is read from `postal_code` in Rust.
pub fn snake(name: &str) -> String {
    let mut out = String::new();
    let mut previous_lower = false;
    for c in name.chars() {
        if c.is_uppercase() && previous_lower {
            out.push('_');
        }
        previous_lower = c.is_lowercase() || c.is_ascii_digit();
        out.extend(c.to_lowercase());
    }
    out
}

impl Ty {
    pub fn has_object(&self) -> bool {
        match self {
            Ty::Object { .. } => true,
            Ty::Array(inner) | Ty::Nullable(inner) => inner.has_object(),
            _ => false,
        }
    }

    /// The Rust stand-in for this TypeScript type. `objects` is the path to
    /// the generated object markers from where the code is written.
    pub fn marker(&self, objects: &str) -> String {
        match self {
            Ty::String | Ty::Strings(_) => format!("{CHECK}::ts::string"),
            Ty::Number => format!("{CHECK}::ts::number"),
            Ty::Boolean => format!("{CHECK}::ts::boolean"),
            Ty::Json | Ty::Unsupported { .. } => format!("{CHECK}::ts::json"),
            Ty::Node => format!("{CHECK}::ts::node"),
            Ty::Array(item) => format!("{CHECK}::ts::Array<{}>", item.marker(objects)),
            Ty::Nullable(inner) => format!("{CHECK}::ts::Nullable<{}>", inner.marker(objects)),
            Ty::Object { name, .. } => format!("{objects}{name}"),
        }
    }

    /// How the type reads in an error message.
    pub fn describe(&self) -> String {
        match self {
            Ty::String => "string".into(),
            Ty::Number => "number".into(),
            Ty::Boolean => "boolean".into(),
            Ty::Json => "any".into(),
            Ty::Node => "ReactNode".into(),
            Ty::Strings(values) => values.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>().join(" | "),
            Ty::Array(item) => format!("{}[]", item.describe()),
            Ty::Nullable(inner) => format!("{} | null", inner.describe()),
            Ty::Object { name, .. } => name.clone(),
            Ty::Unsupported { reason } => reason.clone(),
        }
    }
}

fn prop(json: &Json) -> Prop {
    Prop {
        name: json["name"].as_str().unwrap_or_default().to_string(),
        optional: json["optional"].as_bool().unwrap_or(false),
        ty: ty(&json["type"]),
    }
}

fn ty(json: &Json) -> Ty {
    match json["kind"].as_str().unwrap_or_default() {
        "string" => Ty::String,
        "number" => Ty::Number,
        "boolean" => Ty::Boolean,
        "json" => Ty::Json,
        "node" => Ty::Node,
        "strings" => Ty::Strings(json["values"].as_array().map(|v| v.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default()),
        "array" => Ty::Array(Box::new(ty(&json["item"]))),
        "nullable" => Ty::Nullable(Box::new(ty(&json["inner"]))),
        "object" => Ty::Object {
            name: json["name"].as_str().unwrap_or("Object").to_string(),
            fields: json["fields"].as_array().map(|f| f.iter().map(prop).collect()).unwrap_or_default(),
        },
        _ => Ty::Unsupported { reason: json["reason"].as_str().unwrap_or("a type that cannot be sent").to_string() },
    }
}

fn collect_objects(ty: &Ty, found: &mut BTreeMap<String, Vec<Prop>>) {
    match ty {
        Ty::Array(inner) | Ty::Nullable(inner) => collect_objects(inner, found),
        Ty::Object { name, fields } => {
            // Two different shapes with one name: the first wins. Not handled in this prototype.
            found.entry(name.clone()).or_insert_with(|| fields.clone());
            for field in fields {
                collect_objects(&field.ty, found);
            }
        }
        _ => {}
    }
}

fn ident(name: &str) -> String {
    const KEYWORDS: &[&str] = &["type", "ref", "match", "move", "loop", "impl", "fn", "mod", "use", "in", "for", "as", "box", "dyn", "enum", "struct", "trait", "where", "yield", "async", "await", "const", "static", "unsafe", "extern", "pub", "let", "mut", "if", "else", "while", "return", "break", "continue", "true", "false"];
    if KEYWORDS.contains(&name) {
        format!("r#{name}")
    } else {
        name.to_string()
    }
}

/// The same hash as tools/extract-props.mjs.
pub fn fnv1a64(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}
