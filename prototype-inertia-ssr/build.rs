// PROTOTYPE. Compiles app/*.rsx; every .tsx in resources/js/components is a client component.
fn main() {
    let compiler = rust_rsc_jsx_compiler::Compiler::new("app").client_dir("resources/js/components");
    if let Err(error) = compiler.run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
