//! The TypeScript interface of the app's actions.

use std::any::TypeId;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

use ts_rs::{Config, TypeVisitor, TS};

use crate::actions::{id, registered, FormData, Registered};

const HEAD: &str = "\
// Rust functions that the browser can call. Written by inertia-rsc from each
// function marked #[action]. Do not edit or format this file.
import { serverAction as $serverAction } from 'inertia-rsc/action';
";

/// Where the files go, in the app's folder.
const FOLDER: &str = "resources/js/server";

/// Collects the TypeScript of the types that the actions of one file use.
#[doc(hidden)]
pub struct Types {
    config: Config,
    seen: HashSet<TypeId>,
    declared: BTreeMap<String, String>,
    clash: Option<String>,
}

/// The types of the app's page queries, and what each is called, by its route.
pub(crate) fn queries<'a>(
    queries: impl Iterator<Item = &'a crate::PageQuery>,
) -> Result<(String, BTreeMap<&'a str, String>), String> {
    let mut types = Types::new();
    let names = queries
        .map(|query| (query.path, (query.typed)(&mut types)))
        .collect();
    if let Some(name) = types.clash {
        return Err(format!(
            "two different types of page queries are both called `{name}`: rename one with #[ts(rename = \"...\")]"
        ));
    }
    let declared = types.declared.into_values();
    Ok((declared.map(|code| code + "\n").collect(), names))
}

impl Types {
    fn new() -> Self {
        Self {
            // Rust's 64-bit integers travel as JSON numbers. Those that a
            // browser would round are refused when they are sent.
            config: Config::new().with_large_int("number"),
            seen: HashSet::new(),
            declared: BTreeMap::new(),
            clash: None,
        }
    }

    /// How TypeScript writes this type.
    #[doc(hidden)]
    pub fn name<T: TS + 'static>(&mut self) -> String {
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
            if before.is_some_and(|before| before != declaration) {
                self.clash = Some(name);
            }
        }
        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

/// The code of each file, by its path in [`FOLDER`]: one for each module that has
/// actions. Actions in a module called `tests` are left out.
fn files(actions: impl Iterator<Item = &'static Registered>) -> Result<Files, String> {
    let mut modules: BTreeMap<String, Vec<&Registered>> = BTreeMap::new();
    for action in actions {
        let mut path = action.module.split("::").skip(1).peekable();
        if path.clone().any(|module| module == "tests") {
            continue;
        }
        let file = match path.peek() {
            Some(_) => path.collect::<Vec<_>>().join("/").replace("r#", ""),
            None => "index".to_owned(),
        };
        modules.entry(file + ".ts").or_default().push(action);
    }
    modules
        .into_iter()
        .map(|(path, actions)| Ok((path.clone(), file(&path, actions)?)))
        .collect()
}

pub(crate) type Files = BTreeMap<String, String>;

fn file(path: &str, actions: Vec<&Registered>) -> Result<String, String> {
    let mut types = Types::new();
    let mut functions = BTreeMap::new();
    for action in actions {
        let (arguments, answer) = (action.types)(&mut types);
        let mut names: Vec<String> = Vec::new();
        for name in action.arguments {
            let mut name = camel_case(name);
            while names.contains(&name) {
                name.push('_');
            }
            names.push(name);
        }
        let arguments: Vec<_> = names
            .iter()
            .zip(arguments)
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect();
        let name = camel_case(action.name);
        let code = format!(
            "{}export const {name} = /* @__PURE__ */ $serverAction<({}) => Promise<{answer}>>('{}');",
            comment(action.docs),
            arguments.join(", "),
            id(action.module, action.name),
        );
        if functions.insert(name.clone(), code).is_some() {
            return Err(format!(
                "two actions are both called `{name}` in {FOLDER}/{path}: rename one of the Rust functions"
            ));
        }
    }
    if let Some(name) = types.clash {
        return Err(format!(
            "two different types are both called `{name}` in {FOLDER}/{path}: rename one with #[ts(rename = \"...\")]"
        ));
    }
    let mut out = HEAD.to_owned();
    for code in types.declared.values().chain(functions.values()) {
        out.push('\n');
        out.push_str(code);
        out.push('\n');
    }
    Ok(out)
}

/// What has to change in `folder` to make it hold these files.
#[derive(Debug, Default, PartialEq)]
struct Changes {
    write: Vec<(PathBuf, String)>,
    /// Files of modules that no longer have actions.
    remove: Vec<PathBuf>,
}

fn changes(folder: &Path, files: Files) -> io::Result<Changes> {
    let mut changes = Changes::default();
    let mut present = Vec::new();
    if folder.is_dir() {
        generated(folder, &mut present)?;
    }
    changes.remove = present
        .into_iter()
        .filter(|path| !files.keys().any(|file| folder.join(file) == *path))
        .collect();
    for (file, code) in files {
        let path = folder.join(file);
        // Git may have changed the line endings.
        let current = fs::read_to_string(&path).map(|text| text.replace("\r\n", "\n"));
        if !current.is_ok_and(|current| current == code) {
            changes.write.push((path, code));
        }
    }
    Ok(changes)
}

/// The files in `folder` that were written by this module, and no others.
fn generated(folder: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    let first_line = HEAD.lines().next();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            generated(&path, found)?;
        } else if path.extension().is_some_and(|extension| extension == "ts")
            && fs::read_to_string(&path)?.lines().next() == first_line
        {
            found.push(path);
        }
    }
    Ok(())
}

fn apply(changes: &Changes) -> io::Result<()> {
    for (path, code) in &changes.write {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, code)?;
    }
    changes.remove.iter().try_for_each(fs::remove_file)
}

/// Keep the app's files up to date while it is being developed.
pub(crate) fn write(app: &Path) {
    let changes = files(registered())
        .and_then(|files| changes(&app.join(FOLDER), files).map_err(|error| error.to_string()));
    let written = changes.and_then(|changes| apply(&changes).map_err(|error| error.to_string()));
    if let Err(error) = written {
        laravel::report(laravel::Error::msg(format!(
            "the TypeScript interface of the actions was not written: {error}"
        )));
    }
}

/// See [`check_typescript!`](crate::check_typescript).
#[doc(hidden)]
#[track_caller]
pub fn check_typescript(app: &str) {
    // Rust leaves out a crate that nothing uses, and its actions with it. Do not
    // take that for an app whose actions are gone.
    assert!(
        registered().next().is_some(),
        "this test sees no actions. Put it in the crate that has them, in `src` and not in `tests/`"
    );
    let files = files(registered()).unwrap_or_else(|clash| panic!("{clash}"));
    let changes = changes(&Path::new(app).join(FOLDER), files).expect("the folder can be read");
    apply_or_tell(&changes, "the TypeScript interface of the actions");
}

/// The same for other files in the folder. Those that are not in `files` stay.
#[track_caller]
pub(crate) fn up_to_date(app: &Path, files: Files, what: &str) {
    let mut changes = changes(&app.join(FOLDER), files).expect("the folder can be read");
    changes.remove.clear();
    apply_or_tell(&changes, what);
}

#[track_caller]
fn apply_or_tell(changes: &Changes, what: &str) {
    if *changes == Changes::default() {
        return;
    }
    let paths = changes.write.iter().map(|(path, _)| path);
    let paths: Vec<_> = paths
        .chain(&changes.remove)
        .map(|path| path.display().to_string())
        .collect();
    let paths = paths.join("\n  ");
    if std::env::var_os("CI").is_some() {
        panic!("{what} is out of date. Run this test on your own machine and commit what it writes:\n  {paths}");
    }
    apply(changes).expect("the files can be written");
    panic!("{what} was out of date. These files are now up to date, commit them:\n  {paths}");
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

/// `_max_price` as TypeScript would name it: `maxPrice`. Words that TypeScript
/// keeps for itself get a `_` at the end.
fn camel_case(name: &str) -> String {
    let mut words = name
        .trim_start_matches("r#")
        .split('_')
        .filter(|word| !word.is_empty());
    let first = words.next().unwrap_or("argument").to_owned();
    let mut name = words.fold(first, |name, word| {
        let (head, tail) = word.split_at(word.chars().next().map_or(0, char::len_utf8));
        name + &head.to_uppercase() + tail
    });
    if RESERVED.contains(&name.as_str()) {
        name.push('_');
    }
    name
}

#[rustfmt::skip]
const RESERVED: &[&str] = &[
    "arguments", "await", "break", "case", "catch", "class", "const", "continue", "debugger",
    "default", "delete", "do", "else", "enum", "eval", "export", "extends", "false", "finally",
    "for", "function", "if", "implements", "import", "in", "instanceof", "interface", "let", "new",
    "null", "package", "private", "protected", "public", "return", "static", "super", "switch",
    "this", "throw", "true", "try", "typeof", "undefined", "var", "void", "while", "with", "yield",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn action(module: &'static str, name: &'static str) -> &'static Registered {
        Box::leak(Box::new(Registered {
            module,
            name,
            docs: "",
            arguments: &["r#new", "user_id", "userId"],
            run: |_, _| unreachable!(),
            types: |types| {
                let id = types.name::<u64>();
                (vec![id.clone(), id.clone(), id], "void".to_owned())
            },
            state: |_| None,
        }))
    }

    #[test]
    fn each_module_has_its_own_file() {
        let actions = [
            action("app", "type"),
            action("app::posts", "store"),
            action("app::admin::posts", "store"),
            action("app::posts::tests", "store"),
        ];
        let files = files(actions.into_iter()).unwrap();
        let names: Vec<_> = files.keys().map(String::as_str).collect();
        assert_eq!(names, ["admin/posts.ts", "index.ts", "posts.ts"]);
        assert!(files["index.ts"].contains(
            "export const type = /* @__PURE__ */ $serverAction<(new_: number, userId: number, userId_: number) => Promise<void>>('app::type');"
        ), "{}", files["index.ts"]);
    }

    #[test]
    fn a_name_that_typescript_reserves_is_changed() {
        let files = files([action("app::posts", "delete")].into_iter()).unwrap();
        assert!(files["posts.ts"].contains("export const delete_ = "));
    }

    #[test]
    fn two_actions_with_one_name_are_an_error_that_names_them() {
        let actions = [action("app::a", "get_all"), action("app::a", "getAll")];
        let error = files(actions.into_iter()).unwrap_err();
        assert!(
            error.contains("`getAll` in resources/js/server/a.ts"),
            "{error}"
        );
    }

    #[test]
    fn only_generated_files_are_removed() {
        let folder = std::env::temp_dir().join(format!("inertia-rsc-{}", std::process::id()));
        fs::create_dir_all(folder.join("admin")).unwrap();
        fs::write(folder.join("admin/old.ts"), HEAD).unwrap();
        fs::write(folder.join("mine.ts"), "export {};").unwrap();
        let files = Files::from([("new.ts".to_owned(), "a\nb\n".to_owned())]);

        let first = changes(&folder, files.clone()).unwrap();
        assert_eq!(first.remove, [folder.join("admin/old.ts")]);
        apply(&first).unwrap();
        assert!(folder.join("mine.ts").exists() && !folder.join("admin/old.ts").exists());

        fs::write(folder.join("new.ts"), "a\r\nb\r\n").unwrap();
        assert_eq!(changes(&folder, files).unwrap(), Changes::default());
        fs::remove_dir_all(&folder).unwrap();
    }
}
