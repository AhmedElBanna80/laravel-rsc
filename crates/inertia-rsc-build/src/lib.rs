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
    client_dirs: Vec<PathBuf>,
    clients: BTreeSet<String>,
}

impl Compiler {
    /// Compile every `.rsx` file directly inside `source_dir`.
    pub fn new(source_dir: impl Into<PathBuf>) -> Self {
        Compiler {
            source_dir: source_dir.into(),
            client_dirs: vec![],
            clients: BTreeSet::new(),
        }
    }

    /// Each `.tsx`/`.jsx` file in `dir` is a client component named after the file.
    pub fn client_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.client_dirs.push(dir.into());
        self
    }

    /// Register one client component by name.
    pub fn client(mut self, name: impl Into<String>) -> Self {
        self.clients.insert(name.into());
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
        for dir in &self.client_dirs {
            println!("cargo:rerun-if-changed={}", dir.display());
            for path in files(dir, &["tsx", "jsx"])? {
                self.clients.insert(stem(&path));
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

/// Identifies the client components this binary can name. The browser and Node
/// scripts will carry the same id, so a mismatched deployment can be noticed.
fn build_id(clients: &BTreeSet<String>) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let names = clients.iter().flat_map(|name| name.bytes().chain(*b"\n"));
    for byte in b"1\n".iter().copied().chain(names) {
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
