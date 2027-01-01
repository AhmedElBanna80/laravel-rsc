# VS Code extension

## Overview

Support for `.rsx` files in VS Code: colours, closing tags, and a client for the language server in the app's own
`inertia-rsc` package. How to install it is in [the README](README.md).

## Interface

- `activate` and `deactivate` are what VS Code calls. It loads the extension with the first `.rsx` file.
  [extension.js: `activate`, `deactivate`; package.json: `activationEvents`]
- Settings: `rsx.build`, `rsx.rustAnalyzer.enable`, `rsx.rustAnalyzer.path`. [package.json: `contributes.configuration`]
- The server gets them as the options `build` and `rustAnalyzer`. [extension.js: `initializationOptions`]
- `closingTag(before, after)` gives the closing tag for a `>` that was just typed, or `undefined`. [closing.js: `closingTag`]
- `syntaxes/rsx.tmLanguage.json` has the colours, on top of the Rust grammar of VS Code. [syntaxes/rsx.tmLanguage.json: `source.rsx`]
- `language-configuration.json` has the comments, brackets and indentation.
- Commands: `npm run package`, `npm test`. [package.json: `scripts`]

## Invariants

- The server is the one in the nearest `node_modules`, from the folder of the file up to the open folder, and never
  outside it. If there is none, nothing starts and no message appears. [extension.js: `findServer`, `start`]
- There is one server for each window: that of the first app. [extension.js: `client`]
- It does not run in a folder that the user does not trust, because the server builds the app.
  [package.json: `untrustedWorkspaces`]
- rust-analyzer is the one of the setting, else that of the Rust extension, else the one in the `PATH`. `false` is none.
  [extension.js: `rustAnalyzer`]
- A closing tag comes only after one typed `>`, not after undo or redo. It does not come in Rust types, comparisons
  or line comments. [extension.js: `close`; closing.js: `closingTag`]
- `version` is that of the release tag. Change the file name in the README with it.
  [package.json: `version`; .github/workflows/release.yml]

## Side Effects

- Starts `node` with the server, in the folder that has the package. [extension.js: `LanguageClient`]
- Watches the `.rs`, `.rsx`, `Cargo.toml` and `client-props.json` files for the server. [extension.js: `files`]
- Shows an error message when the server does not start. [extension.js: `showErrorMessage`]
- Changes the open document when it adds a closing tag. [extension.js: `insertSnippet`]

## Verification

In `editors/vscode`, after `npm ci` here and in the root of the repository. The test downloads VS Code and opens a
window. On Linux without a screen, put `xvfb-run -a` in front.

- Run: `npm test`
