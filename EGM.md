# laravel-rsc Blueprint

## System Overview

React server components for Laravel Rust, as an addition to Inertia, which stays as it is. The markup is Rust with JSX, in `.rsx` files. It
is compiled with the app, and not when the app runs. How to use it is in [the README](README.md).

One library in two parts, which work only in the same version: three Rust crates, and the npm package `inertia-rsc`.

1. **When the app is built:** the npm package reads the props of the client components into `client-props.json`. `inertia-rsc-build` turns the
   `.rsx` files into Rust, and checks them against that file.
2. **On a first visit:** Rust renders the page. Inertia's Node process makes the HTML, and the browser takes it over. Slow parts follow in the
   same response.
3. **On a visit by a link:** Rust alone answers.
4. **On an action:** the browser calls a Rust function with a `POST` to the address of the page. The result and the refreshed page come in one
   response.

## Subdirectories & System Boundaries

- Crates: [crates/EGM.md](crates/EGM.md) - the library `inertia-rsc`, its macros and its compiler
- npm package: [js/EGM.md](js/EGM.md) - the browser and Node part, the Vite plugin, the command line and the language server
- Editors: [editors/EGM.md](editors/EGM.md) - VS Code, Zed, Neovim and Helix
- Container: [deploy/EGM.md](deploy/EGM.md) - a container file for apps, and its check
- Scripts: [scripts/EGM.md](scripts/EGM.md) - tests, checks of the checks, new versions, and the plan of a sprint

Without an `EGM.md`, because they are no part of the library: `examples` (apps that show and test it in a browser), `tests` (an app from Laravel's starter,
a small new app, the README, and measurements against Next.js), `docs`, and the first prototypes `poc`, `prototype-inertia-ssr` and `prototype-prop-check`, which stay as
they were.

## Global Invariants

- All crates, the npm package and the editor extensions have one version. [Cargo.toml: `version`; package.json: `version`]
- What the browser and Rust both know is changed on both sides in one commit. The table is in [js/src/EGM.md](js/src/EGM.md), under "Names shared with
  Rust".
- React, `react-dom` and the decoder have one exact version, because the format between them is not a public one. [package.json: `peerDependencies`]
- Anyone can call an action, with any arguments. Each action checks what the visitor may do. [crates/inertia-rsc/src/actions.rs: `run`]
- What is cached for everyone holds nothing of one visitor. [crates/inertia-rsc/src/cache.rs: `refuse_secrets`]
- What [docs/interface.md](docs/interface.md) lists stays as it is until 2.0.
- A change of a folder changes its `EGM.md` too, in the same pull request.

## Global Side Effects

- Running apps use the cache of Laravel, the address of Inertia's Node process, and files in `storage` for pictures. In a local debug
  build they also write TypeScript to `resources/js/server`. [crates/inertia-rsc/src/EGM.md](crates/inertia-rsc/src/EGM.md)
- While you develop, the Vite plugin can build and start the Rust app, and the language server builds it. [js/src/EGM.md](js/src/EGM.md)
- Two scripts use an outside service: `scripts/test.sh post` and `scripts/plan-sprint.py`. Two more read the registries and nextjs.org.
  [scripts/EGM.md](scripts/EGM.md)

## System Verification

- Run: `cargo test --workspace` and `npm test`
- With the browser checks: `scripts/test.sh full`
- For each pull request, GitHub runs [tests.yml](.github/workflows/tests.yml), and [container.yml](.github/workflows/container.yml) when it
  changes the library, the gallery or `deploy/`.
