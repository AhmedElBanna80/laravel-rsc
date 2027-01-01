# crates

## Overview

The three Rust crates of the library. They have one version, from the `Cargo.toml` of the workspace. The npm package in `js/` is the part in the browser
and in Node.

## Subdirectories & Boundaries

- inertia-rsc: [./inertia-rsc/EGM.md](./inertia-rsc/EGM.md) - what apps use: rendering, actions, caches, stored pages
- inertia-rsc-macros: [./inertia-rsc-macros/EGM.md](./inertia-rsc-macros/EGM.md) - its attributes, such as `#[action]` and `#[stored_page]`
- inertia-rsc-build: [./inertia-rsc-build/EGM.md](./inertia-rsc-build/EGM.md) - compiles `.rsx` and `.mdx` files in the build script of an app

## Invariants

- The compiler and the macros write code that calls hidden items of `inertia-rsc`. So the three crates work only in the same version. Change
  both sides together. [inertia-rsc/Cargo.toml: `inertia-rsc-macros`, `inertia-rsc-build`]
- The compiler sets `INERTIA_RSC_BUILD`, and `install!` reads it. `install!` does not compile in an app without the compiler in its `build.rs`.
  [inertia-rsc-build/src/lib.rs: `INERTIA_RSC_BUILD`; inertia-rsc/src/lib.rs: `INERTIA_RSC_BUILD`]

## Verification

- Run: `cargo test -p inertia-rsc`, `cargo test -p inertia-rsc-macros`, `cargo test -p inertia-rsc-build`
- All features: `cargo test -p inertia-rsc --all-features`
- With the examples: `cargo test --workspace`
