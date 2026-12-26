fn main() {
    inertia_rsc_build::Compiler::new("resources/rsx")
        .client_dir("resources/js/components")
        .run_or_exit();
}
