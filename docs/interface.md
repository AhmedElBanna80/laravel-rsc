# The interface

What an app may rely on. From 1.0 on, a change that breaks any of this needs a new major
version. Everything else can change at any time, also when Rust or TypeScript lets you
reach it.

**`inertia-rsc`**

- `Rsc` as a handler argument, `Rsc::render`, `ServerContent`, `RenderFailed` and its `id`
- `rsx_mod!`, `install!`, `check_typescript!`, `is_action`
- `Node` and `Props`
- `#[action]`, `ActionContext`, `FormData`, `FieldErrors`, `redirect`
- `client::Name { .. }` in each `.rsx` module, for objects given to client components

**`inertia-rsc-build`**

- `Compiler::new`, `client_dir`, `run`, `run_or_exit`

**The npm package**

- `inertia-rsc`: `mountWithServerContent`, `Rsc`, `ActionError` and their types
- `inertia-rsc/server`: `renderPages`
- `inertia-rsc/vite`: the plugin, with `clientDir` and `lazy`
- `inertia-rsc/error-boundary`: `ErrorBoundary`
- the command `inertia-rsc props`, with `--check` and `--client-dir`

**In `.rsx` files**

- JSX as in React, `<Suspense>`, `<Link>`, `key`, `ssrFallback`, `{...values}` as the first
  attribute
- the names of modules and components that come from files and folders

**Between the parts.** The Rust crates and the npm package must have the same version. What
they send each other, the headers, `client-props.json` and the files in
`resources/js/server` are written and read by them only.

`inertia_rsc::rust_rsc` is there for code that builds nodes by hand. It follows rust-rsc and
is not covered.
