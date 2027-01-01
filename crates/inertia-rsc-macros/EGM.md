# inertia-rsc-macros

## Overview

The proc-macro crate of `inertia-rsc`. Apps get its macros from `inertia_rsc`, and do not name this crate.

## Subdirectories & Boundaries

- src: [./src/EGM.md](./src/EGM.md) - `#[action]`, `#[typescript]`, `#[page_query]`, `#[use_cache]`, `#[once_per_request]`, `#[stored_page]` and
  `#[derive(CacheProps)]`

## Invariants

- `inertia-rsc` needs exactly the same version of this crate. Raise both together. [../inertia-rsc/Cargo.toml: `inertia-rsc-macros`]
- It depends on `syn`, `quote` and `proc-macro2` only. [Cargo.toml: `dependencies`]

## Verification

- Run: `cargo test -p inertia-rsc-macros`
