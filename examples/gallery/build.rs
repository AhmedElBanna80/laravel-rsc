fn main() {
    inertia_rsc_build::Compiler::new("resources/rsx")
        .mdx_components("crate::gallery", ["h2"])
        .run_or_exit();
}
