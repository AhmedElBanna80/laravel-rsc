# Helix settings

## Overview

Settings that a user copies to an app, and a script that tries them in a real Helix. Where to copy them is in
[the README](../README.md#helix).

## Interface

- `languages.toml` tells Helix about the language `rsx` and the server `inertia-rsc`.
  [languages.toml: `language`, `language-server.inertia-rsc`]
- The server is started with `npx --no inertia-rsc lsp`. [languages.toml: `command`, `args`]
- `check.py` opens a page of the movie app in Helix. [check.py: `page`, `helix`]

## Invariants

- The app is the folder with `build.rs`. [languages.toml: `roots`]
- `.rsx` files use the grammar `rust`, so markup has no colours of its own. The user adds queries that inherit those of
  Rust. [languages.toml: `grammar`]
- `check.py` tests that the server starts, that `gd` finds the file of a component, and that the log has no error. It
  does not test formatting. [check.py: `check`]
- `check.py` leaves the page as it was. [check.py: `before`]

## Side Effects

- `check.py` starts `hx`, with its settings and log in a temporary folder. [check.py: `helix`, `config`, `log`]

## Verification

By hand: no workflow runs it. It needs `hx`, and `examples/movies/run.sh` must have run.

- Run: `editors/helix/check.py`
