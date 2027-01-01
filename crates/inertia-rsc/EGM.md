# inertia-rsc

## Overview

The library that apps use: server components in Rust for Inertia pages, actions, caches and stored pages.

## Subdirectories & Boundaries

- src: [./src/EGM.md](./src/EGM.md) - the whole library
- src/rust_rsc: [./src/rust_rsc/EGM.md](./src/rust_rsc/EGM.md) - node trees and the writer of React's Flight format, copied from another project

The folder `assets` has the font Geist, with its own license. The feature `og` puts it in the program. [src/og.rs: `draw`]

## Interface

Features, all off by default: [Cargo.toml: `features`]

- `ai`: `text_stream` takes the answers of Laravel's AI.
- `images`: the route of `<Image>`, and `picture`.
- `og`: `ImageResponse`.

## Invariants

- `inertia-rsc-macros` and `inertia-rsc-build` must have exactly the same version as this crate. The second one is never built from here: the
  dependency only makes cargo choose that version. [Cargo.toml: `inertia-rsc-macros`, `inertia-rsc-build`]
- `laravel-rust-http` is a part of `laravel-rust`. Raise both together. [Cargo.toml: `laravel-http`, `laravel-rust`]

## Verification

- Run: `cargo test -p inertia-rsc`
- All features: `cargo test -p inertia-rsc --all-features`
