# RSX for Laravel Rust, in Zed

Colours, closing tags, and the language server in the `inertia-rsc` package of your app: errors, completion, jumps and
formatting. What that does is in [the README of the library](../../README.md#in-your-editor).

## Install

It is not in Zed's list of extensions. With this repository on your computer:

1. Install Rust with [rustup](https://rustup.rs). Zed builds the extension with it.
2. In Zed, run `zed: install dev extension` and choose this folder, `editors/zed`. Zed gets the grammar from the commit in
   `extension.toml`, so git must be able to read the repository on GitHub.

## Settings

All of them are optional, in the `settings.json` of Zed or of the project:

```json
{
  "lsp": {
    "inertia-rsc": {
      "settings": { "app": "apps/web" },
      "initialization_options": { "build": "cargo build -p shop", "rustAnalyzer": false }
    }
  }
}
```

- `app`: the folder of your app, when it is not the folder that is open in Zed.
- `build`: the command that compiles the app.
- `rustAnalyzer`: where it is, or `false` for none.
- Is `node_modules` in another folder than the app's? Then start the server yourself, with
  `"binary": { "path": "npx", "arguments": ["--no", "inertia-rsc", "lsp"] }`.

## Changing it

`npm ci` first. `npm run grammar` makes the parser again after a change of `grammar/grammar.js`; commit it, and put that
commit in `extension.toml`. `npm test` checks the grammar and the colours, and `npm run try` starts a Zed with the
extension, on a Mac.

The grammar is [tree-sitter-rust](https://github.com/tree-sitter/tree-sitter-rust) 0.24.2 with markup added
([its licence](grammar/LICENSE-tree-sitter-rust)).
