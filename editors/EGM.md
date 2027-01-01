# Editors

## Overview

Support for `.rsx` files in four editors. Each one starts the language server of the app's own `inertia-rsc` package, so
that the server and the library agree. The server itself is in `js/src`, not here. What users need to know
is in [the README](README.md).

## Subdirectories & Boundaries

- VS Code: [vscode](vscode/EGM.md) - an extension in JavaScript, with its own colours and closing tags.
- Zed: [zed](zed/EGM.md) - an extension in Rust, with its own grammar.
- Neovim: [neovim](neovim/EGM.md) - a settings file to copy.
- Helix: [helix](helix/EGM.md) - a settings file to copy.

## Invariants

- No editor installs the server. VS Code and Zed start `js/dist/props/cli.js` of the package with `node`. Neovim and
  Helix use `npx --no`. [vscode/extension.js: `CLI`; zed/src/lib.rs: `language_server_command`; neovim/rsx.lua: `cmd`;
  helix/languages.toml: `args`]
- So a change of the path of `cli.js`, or of its command `lsp`, changes these files too. [js/src/props/cli.ts: `serve`]
- The server's options are `build` and `rustAnalyzer`. VS Code and Zed pass on those of the user.
  [js/src/lsp.ts: `initializationOptions`; vscode/extension.js: `initializationOptions`;
  zed/src/lib.rs: `language_server_initialization_options`]
- The two extensions have the version of the library. [vscode/package.json: `version`; zed/extension.toml: `version`;
  zed/Cargo.toml: `version`]

## Side Effects

- The server builds the app, which runs its build scripts. So VS Code and Zed wait until the user trusts the folder.
  [vscode/package.json: `untrustedWorkspaces`; zed/README.md: "Install"]

## Verification

- All tests of the repository, with those of VS Code and Zed: `scripts/test.sh`
- On GitHub: the jobs `editor` and `zed`. [.github/workflows/tests.yml]
- Neovim and Helix: by hand, as their files tell.
