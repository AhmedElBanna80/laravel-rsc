//! Compiles `.rsx` files (Rust with JSX in expression position) to plain Rust
//! that calls the `rust-rsc` builders, and checks what they pass to client
//! components. Meant for `build.rs`:
//!
//! ```no_run
//! inertia_rsc_build::Compiler::new("resources/rsx")
//!     .run_or_exit();
//! ```

mod emit;
mod highlight;
mod manifest;
mod mdx;
mod names;
mod parse;
mod suggest;

#[doc(hidden)]
pub use manifest::Manifest;

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::{env, fmt, fs, io};

#[doc(hidden)]
/// A syntax error in an `.rsx` source, with a 1-based position.
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}
impl std::error::Error for Error {}

#[doc(hidden)] // For the tests.
/// Compile one source. `<Name>` is a client component when `clients` has it;
/// every other capitalized tag is a Rust function.
pub fn compile(source: &str, clients: &Manifest) -> Result<String, Error> {
    let pieces = parse::Parser::new(source).file()?;
    emit::Emitter::new(clients, &pieces).file()
}

#[doc(hidden)] // For the tests.
/// What in an `.rsx` source keeps people from using the page.
pub fn warnings(source: &str, clients: &Manifest) -> Result<Vec<Error>, Error> {
    names::warnings(source, source, clients)
}

/// [`compile`] for a debug build, whose markup can change without a build: see quick-markup.ts.
fn compile_quick(source: &str, clients: &Manifest, module: &str) -> Result<emit::Quick, Error> {
    let pieces = parse::Parser::new(source).file()?;
    emit::Emitter::new(clients, &pieces).quick_file(module)
}

/// Build-script front end.
pub struct Compiler {
    source_dir: PathBuf,
    client_dir: Option<PathBuf>,
    mdx: Option<(String, Vec<String>)>,
    heading_ids: bool,
    highlight: bool,
    link: Option<Box<FindPage>>,
}

type FindPage = dyn Fn(&Path, &str) -> Result<String, String>;

/// A heading in Markdown. For [`headings`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Heading {
    /// 1 for `#`, 2 for `##`.
    pub level: u8,
    /// As GitHub makes it: `set-up` for `## Set up`.
    pub id: String,
    pub text: String,
    /// Where it is in the source.
    pub range: Range<usize>,
}

/// The headings in the text of an `.mdx` file, with the ids that the page gives them. For a list of all pages, or to
/// check in [`Compiler::mdx_links`] that `#…` leads somewhere. An `.md` file with a `{` or `<` that no `.mdx` file can have is
/// read as plain Markdown.
pub fn headings(markdown: &str) -> Vec<Heading> {
    mdx::headings_of(markdown).unwrap_or_else(|_| mdx::headings(markdown))
}

impl Compiler {
    /// Compile every `.rsx` file in `source_dir` and its folders, except folders
    /// whose name starts with `_` or `.`.
    pub fn new(source_dir: impl Into<PathBuf>) -> Self {
        Compiler {
            source_dir: source_dir.into(),
            client_dir: None,
            mdx: None,
            heading_ids: false,
            highlight: false,
            link: None,
        }
    }

    /// Each `.tsx`/`.jsx` file in `dir` and its folders is a client component named
    /// after the file, except in folders whose name starts with `_` or `.`. Give the Vite plugin the same folder. What they accept is read
    /// from `client-props.json`, next to that folder.
    ///
    /// Without this it is `resources/js/components`, as in the plugin, if there are
    /// components in it.
    ///
    /// # Panics
    ///
    /// Panics when it is called twice.
    pub fn client_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        let before = self.client_dir.replace(dir.into());
        assert!(
            before.is_none(),
            "call client_dir once: the Vite plugin reads one folder too"
        );
        self
    }

    /// Your own components for the tags that Markdown makes in `.mdx` files, like
    /// `mdx-components.tsx` in Next.js. `mdx_components("crate::mdx", ["h1", "a"])` uses the
    /// components `H1` and `A` of that module. They get what the tag has: `A` has the props
    /// `href` and `children`.
    pub fn mdx_components<T: Into<String>>(
        mut self,
        module: impl Into<String>,
        tags: impl IntoIterator<Item = T>,
    ) -> Self {
        let tags = tags.into_iter().map(Into::into).collect();
        self.mdx = Some((module.into(), tags));
        self
    }

    /// The components of [`mdx_components`](Self::mdx_components) for `h1` to `h6` have a prop `id`. Headings
    /// without a component of their own always have one.
    pub fn mdx_heading_ids(mut self) -> Self {
        self.heading_ids = true;
        self
    }

    /// Code in `.mdx` files gets its colours now, and not by a script in the browser. For Rust, `rsx`, JavaScript, TypeScript, JSON,
    /// TOML and shell commands. Each word that has one is a `<span>` with the class `hl-comment`, `hl-function`, `hl-keyword`,
    /// `hl-meta`, `hl-number`, `hl-string`, `hl-tag` or `hl-type`: the colours are yours.
    pub fn mdx_highlight(mut self) -> Self {
        self.highlight = true;
        self
    }

    /// Where a link in an `.mdx` file leads. The function gets the file and the address in it, and returns the address for the
    /// page. An `Err` stops the build, and names the line. An empty address leaves only the text. An address
    /// with a `{value}` in it is not asked about.
    ///
    /// ```ignore
    /// .mdx_links(|_file, address| match address.strip_suffix(".mdx") {
    ///     None => Ok(address.to_owned()),
    ///     Some(page) if Path::new("resources/rsx/guides").join(address).exists() => Ok(format!("/guides/{page}")),
    ///     Some(_) => Err(format!("there is no guide {address}")),
    /// })
    /// ```
    pub fn mdx_links(
        mut self,
        find: impl Fn(&Path, &str) -> Result<String, String> + 'static,
    ) -> Self {
        self.link = Some(Box::new(find));
        self
    }

    /// [`run`](Self::run), but prints an error plainly and stops the build.
    pub fn run_or_exit(self) {
        if let Err(error) = self.run() {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }

    /// Compile into `OUT_DIR`. Call from `build.rs`.
    pub fn run(self) -> io::Result<()> {
        let out = env::var_os("OUT_DIR")
            .ok_or_else(|| io::Error::other("OUT_DIR not set; call run() from build.rs"))?;
        self.run_to(Path::new(&out))
    }

    /// Compile into the folder `rsx` in `out_dir`, for the tests.
    #[doc(hidden)]
    pub fn run_to(self, out_dir: &Path) -> io::Result<()> {
        let clients = match &self.client_dir {
            Some(dir) => client_components(dir)?,
            None => {
                let dir = Path::new("resources/js/components");
                if dir.is_dir() && !component_files(dir)?.is_empty() {
                    client_components(dir)?
                } else {
                    Manifest::default()
                }
            }
        };
        // What was compiled from a file that is gone must not be found any more.
        let out_dir = out_dir.join("rsx");
        match fs::remove_dir_all(&out_dir) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => fs::create_dir_all(&out_dir)?,
        }
        // Cargo says `release` for each profile that is made from that one.
        let is_debug = env::var("PROFILE").is_ok_and(|profile| profile == "debug");
        // So that this repository tests what a release build gets.
        println!("cargo:rerun-if-env-changed=INERTIA_RSC_QUICK");
        let quick = is_debug && env::var("INERTIA_RSC_QUICK").as_deref() != Ok("false");
        let mut templates = BTreeMap::new();
        println!("cargo:rerun-if-changed={}", self.source_dir.display());
        for path in files(&self.source_dir, &["rsx", "mdx"])? {
            println!("cargo:rerun-if-changed={}", path.display());
            let module = path.strip_prefix(&self.source_dir).unwrap_or(&path);
            let module = module.with_extension("");
            for name in module.iter().map(|name| name.to_string_lossy()) {
                if !is_identifier(&name) {
                    return Err(invalid(format!(
                        "{}: `{name}` cannot be the name of a Rust module, so `rsx_mod!` could not load the file. Use only letters, digits and `_`",
                        path.display()
                    )));
                }
            }
            let failed = |error: Error| invalid(format!("{}:{error}", path.display()));
            let written = fs::read_to_string(&path)?;
            let mut source = written.clone();
            if path.extension().is_some_and(|extension| extension == "mdx") {
                let mdx = self.mdx.as_ref();
                let find = self.link.as_ref();
                let find = find.map(|find| |address: &str| find(&path, address));
                let wishes = mdx::Wishes {
                    components: mdx.map(|(module, tags)| (module.as_str(), tags.as_slice())),
                    heading_ids: self.heading_ids,
                    highlight: self.highlight,
                    link: find.as_ref().map(|find| find as &mdx::FindPage<'_>),
                };
                source = mdx::to_rsx(&source, wishes).map_err(failed)?;
            }
            // The emitter marks the places of templates with this character.
            let code = if quick && !source.contains('\0') {
                let name = module.to_string_lossy();
                let made = compile_quick(&source, &clients, &name).map_err(failed)?;
                templates.insert(made.module, made.templates);
                made.code
            } else {
                compile(&source, &clients).map_err(failed)?
            };
            for warning in names::warnings(&written, &source, &clients).map_err(failed)? {
                println!("cargo:warning={}:{warning}", path.display());
            }
            let compiled = out_dir.join(module).with_extension("rs");
            if compiled.exists() {
                return Err(invalid(format!(
                    "{}: there is an .rsx and an .mdx file with this name, and both would be the same Rust module",
                    path.display()
                )));
            }
            if let Some(folder) = compiled.parent() {
                fs::create_dir_all(folder)?;
            }
            fs::write(compiled, code)?;
        }
        if quick {
            fs::write(out_dir.join("markup.json"), serde_json::to_vec(&templates)?)?;
        }
        println!("cargo:rustc-env=INERTIA_RSC_BUILD={}", clients.build);
        Ok(())
    }
}

fn client_components(dir: &Path) -> io::Result<Manifest> {
    let folder = dir.parent().unwrap_or(Path::new(""));
    let file = folder.join("client-props.json");
    println!("cargo:rerun-if-changed={}", file.display());
    println!("cargo:rerun-if-changed={}", dir.display());
    let command = "Run `npx inertia-rsc props`, or start Vite, to write it";
    let text = fs::read_to_string(&file)
        .map_err(|_| invalid(format!("{} does not exist. {command}", file.display())))?;
    let manifest =
        Manifest::parse(&text).map_err(|error| invalid(format!("{}: {error}", file.display())))?;
    for input in manifest.inputs(folder) {
        println!("cargo:rerun-if-changed={}", input.display());
    }

    let components = component_files(dir)?;
    if let Some(reason) = manifest.stale(folder, &components) {
        return Err(invalid(format!(
            "{} is out of date: {reason}. {command}",
            file.display()
        )));
    }
    for (name, component) in &manifest.components {
        if let Some(error) = &component.unchecked {
            println!("cargo:warning=what <{name}> is given is not checked, because of an error in its file. Fix it and run `npx inertia-rsc props`. {error}");
        }
    }
    Ok(manifest)
}

/// Their paths, as `client-props.json` has them.
fn component_files(dir: &Path) -> io::Result<Vec<String>> {
    let name = stem(dir);
    let files = files(dir, &["tsx", "jsx"])?;
    let files = files
        .iter()
        .filter(|path| is_component(&stem(path)))
        .filter_map(|path| {
            let parts = path
                .strip_prefix(dir)
                .ok()?
                .iter()
                .map(|part| part.to_str());
            let parts: Option<Vec<_>> = parts.collect();
            Some(format!("{name}/{}", parts?.join("/")))
        });
    Ok(files.collect())
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Can this be a tag in `.rsx`? Not for example `helpers` or `SearchBox.test`.
fn is_component(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_identifier(name: &str) -> bool {
    name.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !name.starts_with(|first: char| first.is_numeric())
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// In `dir` and its folders. `js/src/props/reader.ts` finds the same ones.
fn files(dir: &Path, extensions: &[&str]) -> io::Result<Vec<PathBuf>> {
    let entries = fs::read_dir(dir)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", dir.display())))?;
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        let (path, name) = (entry.path(), entry.file_name());
        let name = name.to_string_lossy();
        // Links to folders are not followed.
        if entry.file_type()?.is_dir() {
            if !name.starts_with(['.', '_']) {
                found.extend(files(&path, extensions)?);
            }
        } else if !name.starts_with('.') // Such as an editor's `.#pages.rsx`.
            && path.extension().is_some_and(|e| extensions.iter().any(|x| e == *x))
        {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quick(markup: &str) -> emit::Quick {
        let source = format!("fn page() -> Node {{\n    {markup}\n}}");
        super::compile_quick(&source, &Manifest::default(), "pages").unwrap()
    }

    #[test]
    fn only_a_debug_build_has_templates() {
        let made = quick(r#"<p className='a "b"' hidden title={t}>New 🎬 {1}</p>"#);
        let template = r#"["p",[["className","a \"b\""],["hidden",true],0],["New 🎬 ",1]]"#;
        assert_eq!(made.templates, [template], "{}", made.code);
        let call = format!(
            "::inertia_rsc::quick_markup({:?}, 0, {template:?}, [",
            made.module
        );
        assert!(made.code.contains(&call), "{}", made.code);
        let release =
            super::compile("fn page() -> Node { <p>Old</p> }", &Manifest::default()).unwrap();
        assert!(!release.contains("quick"), "{release}");
    }

    #[test]
    fn a_warning_about_markdown_has_the_line_of_its_file() {
        let written = "---\ntitle: A\n---\n# A\n\ntext\n\n<button></button>\n\n{/* allow-unnamed: the map names it */}\n<button></button>\n\n<input id=\"q\" /><Link href=\"/a\">A</Link>\n\n- [ ] to do\n- [x] done\n\n[](/a)\n";
        let compiled = mdx::to_rsx(written, mdx::Wishes::default()).unwrap();
        let found = names::warnings(written, &compiled, &Manifest::default()).unwrap();
        let lines: Vec<usize> = found.iter().map(|warning| warning.line).collect();
        assert_eq!(lines, [8], "{found:?}");
    }

    #[test]
    fn a_template_starts_on_its_own_line() {
        let made = quick("<Card\n title=\"x\"\n name={<b>hi</b>}\n>\n\n<i>{a}</i></Card>");
        let lines: Vec<&str> = made.code.lines().collect();
        assert!(lines[3].contains("quick_markup("), "{}", made.code);
        assert!(lines[6].starts_with("a)"), "{}", made.code);
    }

    /// What reads a template allows 128 lists in each other, and a tag is two.
    #[test]
    fn very_deep_markup_is_in_more_than_one_template() {
        let made = quick(&format!("{}{{1}}{}", "<b>".repeat(120), "</b>".repeat(120)));
        assert!(made.templates.len() > 1);
        for template in &made.templates {
            serde_json::from_str::<serde_json::Value>(template).unwrap();
        }
    }

    /// Then the running app can draw the second with the holes of the first. What it draws: tests/fixture/tests/quick_markup.rs.
    #[test]
    fn the_name_of_a_module_says_whether_only_markup_has_changed() {
        let same = [
            ("<p>{a}</p>", "<b id=\"x\">{a}</b>"),
            ("<p>{a}</p>", "<div>\n<hr/>\n<p>\n{a}</p></div>"),
            (
                "<p>{\"a\"}{b}</p>",
                "<p title={\"c\"}>{\"d \\\"\\u{e9}\"}<b>e</b>{b}</p>",
            ),
            ("<p>{a + b}</p>", "<p>{a // tax\n + b}</p>"),
            ("<p>{x.map(|i|\n i)}</p>", "<p>{x.map(|i| i)}</p>"),
            ("<><hr/>{a}</>", "<>{a}<hr/></>"),
            (
                "<ul>{x.map(|i| <Card i={i} />)}</ul>",
                "<ul>{x.map(|i| <li><Card i={i} /></li>)}</ul>",
            ),
            ("<Card>New</Card>", "<Card><b>Newer</b> and more</Card>"),
            (
                "<Link href=\"/a\">A</Link>",
                "<p>\n<Link href=\"/a\">A</Link></p>",
            ),
            (
                "<a className=\"x\" {...r} />",
                "<a {...r} className=\"x\" />",
            ),
        ];
        for (old, new) in same {
            assert_eq!(quick(old).module, quick(new).module, "{old} and {new}");
        }
        let others = [
            ("<p>{a}</p>", "<p>{b}</p>"),
            ("<p>{a}{b}</p>", "<p>{b}{a}</p>"),
            ("<p>{a}</p>", "<p title={a}></p>"),
            ("<p title={a} />", "<p lang={a} />"),
            ("<p>{a // tax\n + b}</p>", "<p>{a // tax + b\n}</p>"),
            ("<p>{f(\"a b\")}</p>", "<p>{f(\"a  b\")}</p>"),
            ("<p>{f(\"/* a */\")}</p>", "<p>{f(\"\")}</p>"),
            ("<p>{\"a\"}</p>", "<p>{\"a\" + b}</p>"),
            ("<p>{\"a\"}</p>", "<p>{\"\\u{+41}\"}</p>"),
            ("<p>{\"a\"}</p>", "<p>{\"a\r\n\"}</p>"),
            ("<p>{r#\"a // b\"#}</p>", "<p>{r#\"a \"#}</p>"),
            ("<p>{a & &b}</p>", "<p>{a && b}</p>"),
            ("<p>{return a}</p>", "<p>{returna}</p>"),
            ("<Card i={1} />", "<Card i={2} />"),
            ("<Card i=\"1\" />", "<Card i=\"2\" />"),
            ("<Link href=\"/a\">A</Link>", "<Link href=\"/b\">A</Link>"),
            ("<p>{x.map(|i| i)}</p>", "<p>{x.map(|i| <b>{i}</b>)}</p>"),
        ];
        for (old, new) in others {
            assert_ne!(quick(old).module, quick(new).module, "{old} and {new}");
        }
    }

    #[test]
    fn the_texts_of_a_markdown_file_are_in_its_templates() {
        let module = |source: &str| {
            let rsx = crate::mdx::to_rsx(source, crate::mdx::Wishes::default()).unwrap();
            let made = super::compile_quick(&rsx, &Manifest::default(), "guide").unwrap();
            made.module
        };
        let old = module("# One\n\nA text with {1}.\n\n- a\n");
        let new = "# One\n\nA *new* \"text\" with {1}, `code` and\nmore é.\n\n- a\n- b\n\n![c](d.jpg)\n\n> e\n";
        assert_eq!(old, module(new));
        assert_ne!(old, module("# Two\n\nA text with {1}.\n\n- a\n"));
        assert_ne!(old, module("# One\n\nA text with {2}.\n\n- a\n"));
    }

    #[test]
    fn only_files_that_can_be_a_tag_are_components() {
        let names = ["SearchBox", "helpers", "SearchBox.test", "A_1", "Zoé"];
        assert_eq!(names.map(is_component), [true, false, false, true, false]);
    }
}
