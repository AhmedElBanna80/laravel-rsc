# RSX for Laravel Rust, in Zed

Colours, closing tags, and the language server in the `inertia-rsc` package of your app: errors, completion, jumps and
formatting. What that does is in [the README of the library](../../README.md#in-your-editor).

Tried out in Zed 1.32 on a Mac, by `npm run try`: Zed loads the language, starts the server, and tells it of files that
change, and the server builds the app. The colours are tested without Zed. **Nobody has looked at these in Zed yet:** the
colours on screen, closing tags, indentation, the outline, and what Zed shows of errors, completion, jumps and formatting. The other editors get
those from the same server. A cargo `target-dir` of another name inside your app can make a build start another one.

## Install

It is not in Zed's list of extensions, and these steps are not tried yet: they need the commit in `extension.toml` on
GitHub. With this repository on your computer:

1. Install Rust with [rustup](https://rustup.rs). Zed builds the extension with it.
2. Run `npm install` in your app: the server is in its `inertia-rsc` package. For suggestions in Rust, also
   `rustup component add rust-analyzer rust-src`.
3. In Zed, run `zed: install dev extension` and choose this folder, `editors/zed`. Zed gets the grammar from the commit in
   `extension.toml`, so git must be able to read the repository on GitHub.
4. Open your app, and trust it when Zed asks. Before that Zed starts no server, because this one runs your app's build.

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

## What it does not do

In a macro, markup right after a `}` or in a `$(…)*` has no colours of its own, and a `//` or a lone `"` in its text can
spoil those of the rest of the file.

## Changing it

`npm ci` first. `npm run grammar` makes the parser again after a change of `grammar/grammar.js`; commit it, and put that
commit in `extension.toml`. Merge it with a merge commit: after a squash or a rebase that commit is not in `master`, and
Zed may not find it. `npm test` checks the grammar and the colours, and `npm run try` starts a Zed with the
extension, on a Mac.

The grammar is [tree-sitter-rust](https://github.com/tree-sitter/tree-sitter-rust) 0.24.2 with markup added
([its licence](grammar/LICENSE-tree-sitter-rust)).
