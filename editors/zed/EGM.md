# Zed extension

## Overview

Support for `.rsx` files in Zed: a grammar, colours and other queries, and the start of the language server.
How to install and set it up is in [the README](README.md).

## Interface

- [src](src/EGM.md): the Rust code that gives Zed the command of the language server.
- `extension.toml`: what Zed reads first. It names the server `inertia-rsc`, the language `RSX`, and where the grammar is.
  [extension.toml: `language_servers.inertia-rsc`, `grammars.rsx`]
- `languages/rsx/config.toml`: the file ending, comments, brackets and closing tags.
  [languages/rsx/config.toml: `path_suffixes`, `jsx_tag_auto_close`]
- `languages/rsx/*.scm`: the queries for brackets, colours, indentation, macros, outline, and places with other rules.
- `grammar/grammar.js`: the grammar of Rust (`rust.js`) with markup where an expression may be.
  [grammar/grammar.js: `_expression_except_range`, `_jsx`]
- Commands: `npm run grammar`, `npm test`, `npm run try`. [package.json: `scripts`]

## Invariants

`npm test` checks the first five. [test/check.mjs]

- `version` in `extension.toml` and `Cargo.toml` is that of the `package.json` of the repository. [test/check.mjs: `version`]
- `rev` in `extension.toml` is a commit with the same grammar as here. So commit a grammar change first, then put that
  commit in `rev`. [test/check.mjs: `rev`]
- `grammar/src/parser.c` is what `npm run grammar` makes. Do not edit it by hand. [test/check.mjs: `committed`]
- The grammar reads all `.rsx` files in git, except those in `fixture/resources/wrong`. [test/check.mjs: `pages`]
- Each query works with the grammar, and the tested colours and indentation are right.
  [test/check.mjs: `languages`, `colours`, `depths`]
- The grammar and the compiler must agree on where markup starts. `BEFORE` follows `rust`, and the test cases follow
  `jsx_ahead`, both in `crates/inertia-rsc-build/src/parse.rs`. No test compares the two lists.
  [grammar/grammar.js: `BEFORE`; test/check.mjs: `isMarkup`, `isRust`]
- The last of the `externals` stays last: it tells the scanner that the parser recovers from an error.
  [grammar/grammar.js: `externals`]
- Merge a grammar change with a merge commit, or `rev` is not in `master`. [README.md: "Changing it"]
- This crate is not in the workspace of the repository. Zed builds it alone, for WebAssembly. [Cargo.toml: `workspace`]

## Side Effects

- `npm run grammar` and `npm test` both write the parser in `grammar/src`. [package.json: `grammar`; test/check.mjs: `treeSitter`]
- To install it, Zed builds the crate and gets the grammar from GitHub. [README.md: "Install"]
- `npm run try` builds the crate, opens Zed, and lets it build the movie app. For that it saves `examples/movies/src/main.rs` again, unchanged. [test/try.py: `opened`, `use`]

## Verification

In `editors/zed`, after `npm ci`. The test needs the git history, for `rev`.

- Run: `npm test`
- Run: `cargo fmt --check && cargo clippy --release --locked --target wasm32-wasip2 -- -D warnings`
- By hand, on a Mac with Zed closed, after `examples/movies/run.sh`: `npm run try`
