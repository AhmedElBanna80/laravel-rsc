# `.rsx` files in your editor

All of these start the language server that is in the `inertia-rsc` package of your app. What it does is in
[the README of the library](../README.md#in-your-editor).

| Editor | How | Tried out |
|---|---|---|
| VS Code | [The extension](vscode/README.md) | All of it, by its own tests |
| Neovim 0.12 | Copy [neovim/rsx.lua](neovim/rsx.lua) to `plugin/` in your configuration | Completion, jumps and formatting (`neovim/check.lua`). Not the colours |
| Helix | See below | Start and jumps, in 25.07 (`helix/check.py`) |
| Zed | [The extension](zed/README.md) | That it starts and builds, in Zed 1.32 on a Mac (`zed/test/try.py`), and the colours without Zed (`zed/test/check.mjs`). Not what Zed shows, nor the closing tags |
| JetBrains | Not yet | A new language needs an extension there, and there is none |

## Helix

Copy [helix/languages.toml](helix/languages.toml) to `.helix/` in your app. For the colours of Rust in these files:

```sh
mkdir -p ~/.config/helix/runtime/queries/rsx
for query in highlights injections indents textobjects; do
  echo '; inherits: rust' > ~/.config/helix/runtime/queries/rsx/$query.scm
done
```

`hx --health rsx` tells what it has found.
