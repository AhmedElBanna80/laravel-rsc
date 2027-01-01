# Neovim settings

## Overview

One file that a user copies to the Neovim configuration, and a script that tries it. It is for Neovim 0.12.

## Interface

- `rsx.lua` adds the file type `rsx`, and sets up and enables the server `inertia_rsc`.
  [rsx.lua: `vim.filetype.add`, `vim.lsp.config`, `vim.lsp.enable`]
- The server is started with `npx --no inertia-rsc lsp`, in the folder of the app. [rsx.lua: `cmd`]
- `check.lua` opens a page of the movie app and asks the server what an editor asks. [check.lua: `ask`]

## Invariants

- The app is the folder with `build.rs`. Without that folder no server starts. [rsx.lua: `root_markers`, `workspace_required`]
- `--no` stays: npx must never get a package from the registry. [rsx.lua: `cmd`]
- The name `inertia_rsc` is the same in both files. [rsx.lua: `vim.lsp.config`; check.lua: `vim.lsp.get_clients`]
- The colours are those of Rust. Without a parser for Rust there are none, and no error. [rsx.lua: `vim.treesitter.start`]
- `check.lua` tests the file type, the folder of the app, completion, a jump and formatting. It does not test the
  colours. [check.lua: `check`]

## Side Effects

- Neovim starts the server when an `.rsx` file of an app opens. [rsx.lua: `vim.lsp.enable`]
- `check.lua` changes the page only in the editor, and does not save it. [check.lua: `nvim_buf_set_lines`]

## Verification

By hand: no workflow runs it. Run it in the root of the repository. The movie app needs its `node_modules`.

- Run: `nvim --headless --clean -u editors/neovim/rsx.lua -l editors/neovim/check.lua`
