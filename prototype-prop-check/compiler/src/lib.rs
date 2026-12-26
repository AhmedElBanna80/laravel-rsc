//! Compiles `.rsx` files (Rust with JSX in expression position) to plain Rust
//! that calls the `rust-rsc` builders. Meant for `build.rs`.
//!
//! PROTOTYPE copy of poc/compiler. The change: client components are checked
//! against `client-props.json`, the description of their props that
//! tools/extract-props.mjs reads from the .tsx files. See props.rs and emit.rs.

mod emit;
mod parse;
pub mod props;

use props::Manifest;
use std::path::{Path, PathBuf};
use std::{env, fmt, fs, io};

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

/// Compile one source. `<Name>` is a client component when `Name` is in
/// `clients`; every other capitalized tag is a Rust function.
pub fn compile(source: &str, clients: &Manifest) -> Result<String, Error> {
    let pieces = parse::Parser::new(source).file()?;
    emit::Emitter::new(clients).file(&pieces)
}

/// Build-script front end.
pub struct Compiler {
    source_dir: PathBuf,
    client_dirs: Vec<PathBuf>,
    client_props: Option<PathBuf>,
}

impl Compiler {
    /// Compile every `.rsx` file directly inside `source_dir`.
    pub fn new(source_dir: impl Into<PathBuf>) -> Self {
        Compiler { source_dir: source_dir.into(), client_dirs: vec![], client_props: None }
    }

    /// Each `.tsx`/`.jsx` file in `dir` is a client component named after the file.
    pub fn client_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.client_dirs.push(dir.into());
        self
    }

    /// The description of every client component's props, written by
    /// tools/extract-props.mjs. Paths inside it are relative to its folder.
    pub fn client_props(mut self, file: impl Into<PathBuf>) -> Self {
        self.client_props = Some(file.into());
        self
    }

    /// Compile into `OUT_DIR`. Call from `build.rs`.
    pub fn run(self) -> io::Result<()> {
        let out = env::var_os("OUT_DIR")
            .ok_or_else(|| io::Error::new(io::ErrorKind::Other, "OUT_DIR not set; call run() from build.rs"))?;
        self.run_to(Path::new(&out))
    }

    /// Compile into `out_dir`.
    pub fn run_to(self, out_dir: &Path) -> io::Result<()> {
        let invalid = |message: String| io::Error::new(io::ErrorKind::InvalidData, message);
        let file = self.client_props.as_deref().ok_or_else(|| invalid("call client_props() first".into()))?;
        println!("cargo:rerun-if-changed={}", file.display());
        let text = fs::read_to_string(file)
            .map_err(|_| invalid(format!("{} does not exist. Run `npm run props` to create it.", file.display())))?;
        let manifest = Manifest::parse(&text).map_err(|e| invalid(format!("{}: {e}", file.display())))?;

        // The description must match the .tsx files as they are now.
        let root = file.parent().unwrap_or(Path::new(".")).canonicalize()?;
        let mut client_files = Vec::new();
        for dir in &self.client_dirs {
            println!("cargo:rerun-if-changed={}", dir.display());
            for path in files(dir, &["tsx", "jsx"])? {
                let path = path.canonicalize()?;
                client_files.push(path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/"));
            }
        }
        for input in manifest.inputs.keys() {
            println!("cargo:rerun-if-changed={}", root.join(input).display());
        }
        manifest.check_fresh(&root, &client_files)?;

        println!("cargo:rerun-if-changed={}", self.source_dir.display());
        for path in files(&self.source_dir, &["rsx"])? {
            println!("cargo:rerun-if-changed={}", path.display());
            let code = compile(&fs::read_to_string(&path)?, &manifest)
                .map_err(|e| invalid(format!("{}:{e}", path.display())))?;
            fs::write(out_dir.join(stem(&path) + ".rs"), code)?;
        }
        Ok(())
    }
}

fn stem(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn files(dir: &Path, extensions: &[&str]) -> io::Result<Vec<PathBuf>> {
    let entries = fs::read_dir(dir)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", dir.display())))?;
    let mut found = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_some_and(|e| extensions.iter().any(|x| e == *x)) {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}
