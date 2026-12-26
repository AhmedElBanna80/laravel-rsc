fn main() {
    // tests/cases.rs builds the folder `wrong`, which must not compile.
    println!("cargo:rerun-if-env-changed=PROP_CASES");
    let folder = std::env::var("PROP_CASES").unwrap_or("rsx".into());
    inertia_rsc_build::Compiler::new(format!("resources/{folder}"))
        .client_dir("resources/js/components")
        .run_or_exit();
}
