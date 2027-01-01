# Zed extension code

## Overview

The Rust part of the Zed extension. It tells Zed which command starts the language server in the app's own
`inertia-rsc` package. Zed starts the process, not this code.

## Interface

- `Rsx` is the extension that Zed loads. [lib.rs: `Rsx`, `register_extension!`]
- `language_server_command` gives the command. [lib.rs: `language_server_command`]
  - With `binary.path` in the settings: that path, with `binary.arguments`, and `binary.env` added to the environment.
  - Else: `node <project>/<app>/node_modules/inertia-rsc/js/dist/props/cli.js lsp`.
- The setting `app` is the folder of the app in the project. Without it, the app is the project folder.
  [lib.rs: `language_server_command`]
- `language_server_initialization_options` hands the user's `initialization_options` to the server, unchanged.
  [lib.rs: `language_server_initialization_options`]

## Invariants

- The server is that of the app, so that the server and the library agree. This code installs none. [lib.rs: `language_server_command`]
- Without `binary.path`, the app's `package.json` must contain `"inertia-rsc"`. Else the user gets an error that names
  the setting `app`. [lib.rs: `language_server_command`]
- It does not check that the server's file exists: Zed does not tell what is in `node_modules`.
  [lib.rs: `language_server_command`]
- `node` is the one that the project finds, else the one of Zed. [lib.rs: `which`, `node_binary_path`]

## Side Effects

- Reads the Zed settings, the shell environment of the project, and the app's `package.json`.
  [lib.rs: `LspSettings::for_worktree`, `shell_env`, `read_text_file`]
- Writes no files.

## Verification

In `editors/zed`. `npm test` there does not compile this code.

- Run: `cargo fmt --check && cargo clippy --release --locked --target wasm32-wasip2 -- -D warnings`
