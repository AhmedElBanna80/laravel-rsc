fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
    inertia_rsc_build::Compiler::new("resources/rsx").run_or_exit();
}
