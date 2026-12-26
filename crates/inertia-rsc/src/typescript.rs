//! The TypeScript interface of the app's actions.

use std::any::TypeId;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use ts_rs::{Config, TypeVisitor, TS};

use crate::actions::{registered, FormData};

const HEAD: &str = "\
// The Rust functions that this app's pages can call. Written by inertia-rsc from
// each function marked #[action]. Do not edit.
";

/// Collects the TypeScript of the types that actions use.
#[doc(hidden)]
pub struct Types {
    config: Config,
    seen: HashSet<TypeId>,
    declared: BTreeMap<String, String>,
}

impl Types {
    /// How TypeScript writes this type.
    pub(crate) fn name<T: TS + 'static>(&mut self) -> String {
        self.visit::<T>();
        T::name(&self.config)
    }
}

impl TypeVisitor for Types {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if !self.seen.insert(TypeId::of::<T>()) {
            return;
        }
        // Only types with a declaration of their own have a file. `FormData` is
        // the browser's.
        if T::output_path().is_some() && TypeId::of::<T>() != TypeId::of::<FormData>() {
            let name = T::ident(&self.config);
            let docs = T::docs().map_or_else(String::new, |docs| docs.trim_end().to_owned() + "\n");
            let declaration = format!("{docs}export {}", T::decl(&self.config));
            let before = self.declared.insert(name.clone(), declaration.clone());
            assert!(
                before.is_none_or(|before| before == declaration),
                "two types that actions use are both called `{name}`: rename one with #[ts(rename = \"...\")]"
            );
        }
        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

/// The TypeScript interface of the app's actions: a type for each function
/// marked `#[action]`, and the types those use. While you develop, the app
/// writes it to `resources/js/actions.ts`. Commit that file, and test that it is
/// up to date:
///
/// ```ignore
/// assert_eq!(include_str!("../resources/js/actions.ts"), inertia_rsc::typescript());
/// ```
///
/// Actions in a module called `tests` are left out.
///
/// # Panics
///
/// Panics when two actions, or two types, have the same name in TypeScript.
pub fn typescript() -> String {
    let mut types = Types {
        // Rust's 64-bit integers travel as JSON numbers.
        config: Config::new().with_large_int("number"),
        seen: HashSet::new(),
        declared: BTreeMap::new(),
    };
    let mut functions = BTreeMap::new();
    for action in registered() {
        if action.module.split("::").any(|module| module == "tests") {
            continue;
        }
        let (arguments, answer) = (action.types)(&mut types);
        let arguments: Vec<_> = action
            .arguments
            .iter()
            .zip(arguments)
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect();
        let name = pascal_case(action.name);
        let code = format!(
            "{}export type {name} = ({}) => Promise<{answer}>;",
            comment(action.docs),
            arguments.join(", ")
        );
        assert!(
            functions.insert(name.clone(), code).is_none(),
            "two actions are both called `{}`: rename one, because they share one TypeScript file",
            action.name
        );
    }
    if let Some(name) = functions
        .keys()
        .find(|name| types.declared.contains_key(*name))
    {
        panic!("an action and a type are both called `{name}` in TypeScript: rename one");
    }
    let mut out = HEAD.to_owned();
    for code in types.declared.values().chain(functions.values()) {
        out.push('\n');
        out.push_str(code);
        out.push('\n');
    }
    out
}

/// Keep the app's file up to date while it is being developed.
pub(crate) fn write(app: &Path) {
    let folder = app.join("resources/js");
    if registered().next().is_none() || !folder.is_dir() {
        return;
    }
    let file = folder.join("actions.ts");
    let code = typescript();
    if fs::read_to_string(&file).is_ok_and(|current| current == code) {
        return;
    }
    if let Err(error) = fs::write(&file, code) {
        laravel::report(error);
    }
}

fn comment(docs: &str) -> String {
    let docs = docs.trim().replace("*/", "*\\/");
    match docs.lines().count() {
        0 => String::new(),
        1 => format!("/** {docs} */\n"),
        _ => {
            let lines: String = docs
                .lines()
                .map(|line| format!(" * {line}").trim_end().to_owned() + "\n")
                .collect();
            format!("/**\n{lines} */\n")
        }
    }
}

/// `add_note` as TypeScript names types: `AddNote`.
fn pascal_case(name: &str) -> String {
    name.split('_')
        .map(|word| {
            let (head, tail) = word.split_at(word.chars().next().map_or(0, char::len_utf8));
            head.to_uppercase() + tail
        })
        .collect()
}
