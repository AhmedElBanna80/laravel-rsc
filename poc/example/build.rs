fn main() {
    if let Err(error) = rust_rsc_jsx_compiler::Compiler::new("app").client_dir("components").run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
