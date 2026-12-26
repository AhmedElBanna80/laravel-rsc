// PROTOTYPE. Compiles the .rsx files in app/ (or in RSX_DIR, which the runner
// uses to try each deliberately wrong file in cases/).
fn main() {
    println!("cargo:rerun-if-env-changed=RSX_DIR");
    let dir = std::env::var("RSX_DIR").unwrap_or_else(|_| "app".into());
    let compiler = prop_check_compiler::Compiler::new(dir)
        .client_dir("../components")
        .client_props("../client-props.json");
    if let Err(error) = compiler.run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
