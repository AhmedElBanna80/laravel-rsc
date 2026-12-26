//! Compiles `.rsx` files (Rust with JSX in expression position) to plain Rust
//! that calls the `rust-rsc` builders. No dependencies; meant for `build.rs`:
//!
//! ```no_run
//! inertia_rsc_build::Compiler::new("resources/rsx")
//!     .client_dir("resources/js/components")
//!     .run_or_exit();
//! ```

mod emit;
mod parse;

use std::collections::BTreeSet;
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
pub fn compile(source: &str, clients: &BTreeSet<String>) -> Result<String, Error> {
    let pieces = parse::Parser::new(source).file()?;
    emit::Emitter::new(clients).file(&pieces)
}

/// Build-script front end.
pub struct Compiler {
    source_dir: PathBuf,
    client_dir: Option<PathBuf>,
    clients: BTreeSet<String>,
}

impl Compiler {
    /// Compile every `.rsx` file directly inside `source_dir`.
    pub fn new(source_dir: impl Into<PathBuf>) -> Self {
        Compiler {
            source_dir: source_dir.into(),
            client_dir: None,
            clients: BTreeSet::new(),
        }
    }

    /// Each `.tsx`/`.jsx` file directly in `dir` is a client component named after
    /// the file. Give the Vite plugin the same folder.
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

    /// Compile into `out_dir`.
    pub fn run_to(mut self, out_dir: &Path) -> io::Result<()> {
        if let Some(dir) = &self.client_dir {
            println!("cargo:rerun-if-changed={}", dir.display());
            for path in files(dir, &["tsx", "jsx"])? {
                let name = stem(&path);
                if is_component(&name) {
                    self.clients.insert(name);
                }
            }
        }
        println!("cargo:rerun-if-changed={}", self.source_dir.display());
        for path in files(&self.source_dir, &["rsx"])? {
            println!("cargo:rerun-if-changed={}", path.display());
            let code = compile(&fs::read_to_string(&path)?, &self.clients).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{}:{e}", path.display()),
                )
            })?;
            fs::write(out_dir.join(stem(&path) + ".rs"), code)?;
        }
        println!(
            "cargo:rustc-env=INERTIA_RSC_BUILD={}",
            build_id(&self.clients)
        );
        Ok(())
    }
}

/// Can this be a tag in `.rsx`? Not for example `helpers` or `SearchBox.test`.
fn is_component(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Identifies the client components this binary can name: FNV-1a over the sorted
/// names. The Vite plugin computes the same id for the browser and Node scripts,
/// in `js/src/vite.ts`, so that a mismatched deployment is noticed.
fn build_id(clients: &BTreeSet<String>) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in clients.iter().flat_map(|name| name.bytes().chain(*b"\n")) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn files(dir: &Path, extensions: &[&str]) -> io::Result<Vec<PathBuf>> {
    let entries = fs::read_dir(dir)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", dir.display())))?;
    let mut found = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|e| extensions.iter().any(|x| e == *x))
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

    #[test]
    fn the_build_id_is_the_one_that_the_vite_plugin_computes() {
        // The same names and id are in js/test/vite.test.mjs.
        let names = ["SearchBox", "FavoriteButton"].map(str::to_owned);
        assert_eq!(build_id(&names.into()), "f9eac3f0d01217f8");
    }

    #[test]
    fn only_files_that_can_be_a_tag_are_components() {
        let names = ["SearchBox", "helpers", "SearchBox.test", "A_1", "Zoé"];
        assert_eq!(names.map(is_component), [true, false, false, true, false]);
    }
}
