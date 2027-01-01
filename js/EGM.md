# The npm Package

## Overview

All of the npm package `inertia-rsc`, except its `package.json`, which is at the root of the repository. The crates and the
package work only in the same version. A source in brackets is `file:symbol`.

## Subdirectories & Boundaries

- Source: [src](src/EGM.md) - the runtime for the browser and Node, the Vite plugin, the command line and the language server.
- Command line and props: [src/props](src/props/EGM.md) - the program `inertia-rsc`, and the reader of client components.
- Guide for coding agents: [agents/SKILL.md](agents/SKILL.md) and [agents/guide.md](agents/guide.md) - for those who write an
  app, not for work on this package. `init` copies `SKILL.md` into an app that has `.agents/skills`. [src/init.ts:`SKILL`]
- `test` - the tests, for `node --test`. They import the built files.
- `dist` - what `npm run build` makes of `src`. It is not in git. Do not edit it.
- [LICENSE-rust-rsc](LICENSE-rust-rsc) - the license of the code that `registry.ts` is adapted from.
  [src/registry.ts: first comment]

## Invariants

- Apps get only `js/agents`, `js/dist` and `js/LICENSE-rust-rsc`, and can import only what `exports` names. A new public file
  needs an entry there. [package.json:`files`, `exports`]
- `dist` has the same folders as `src`. The `bin`, the editors and `init` use paths in the package, so moving a file can break
  them. [tsconfig.json:`outDir`; package.json:`bin`; src/init.ts:`SKILL`]
- React, its DOM package and its decoder are of one exact version. [package.json:`peerDependencies`]

## Side Effects

- `npm install` at the root builds `dist`. [package.json:`prepare`]
- `npm test` builds `dist` again, and may install the packages of `examples/venues`. [package.json:`test`]

## Verification

- Run: `npm test` at the root of the repository.
