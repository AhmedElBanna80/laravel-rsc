# inertia-rsc-build

## Overview

The compiler for `.rsx` and `.mdx` files. An app calls it in `build.rs`, as a build dependency. It does not depend on
`inertia-rsc`, but the code it writes does.

## Subdirectories & Boundaries

- src: [./src/EGM.md](./src/EGM.md) - `Compiler`, the parser, the emitter, the check of props, and Markdown

The folder `tests/fixture` is an app with right and wrong uses of client components. It is a member of the workspace, with the
name `prop-cases`. `tests/cases.rs` builds it. [tests/cases.rs: `fixture`]

## Invariants

- Only the `inertia-rsc` of the same version understands the output. That crate asks cargo for exactly this version.
  [../inertia-rsc/Cargo.toml: `inertia-rsc-build`]
- `js/test/props.test.mjs` fails when the fixture's `client-props.json` is out of date. `npx inertia-rsc props` writes it; do not edit it by
  hand.
  [tests/cases.rs: `client-props.json`]

## Verification

- Run: `cargo test -p inertia-rsc-build`
