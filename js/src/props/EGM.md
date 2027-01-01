# Props and the Command Line

## Overview

Two files. `reader.ts` reads the props of every client component with TypeScript, and writes them to `client-props.json`.
The Rust build checks `.rsx` files against that file. `cli.ts` is the program `inertia-rsc`, the `bin` of the package. Most
of its commands do their work in [the folder above](../EGM.md). A source in brackets is `file:symbol`.

## Interface

**Commands** [cli.ts:`USAGE`]

| Command | What it does | Exit code 1 |
| --- | --- | --- |
| `init [--no-install]` | Adds the library to the app in this folder, and installs React and its decoder. `--no-install` only names the install command. [cli.ts:`setUp`] | This is no app for it. A failed install is listed under "Left to you", with exit code 0. |
| `make page <Name> [--path /x]` | Makes the markup, handler, client page and route of a new page. [cli.ts:`make`] | It cannot make the page. |
| `upgrade [--no-install]` | Brings the app to the version of this package, installs the packages, and tells what to change by hand. [cli.ts:`bringUp`] | Changes that are not committed, an app that is newer, one without the library or its files, or another version of Laravel. Not a failed install, as with `init`. |
| `doctor [--url <address>]` | Says what is wrong in this app. With `--url` it also looks at that page. [cli.ts:`examineApp`] | A finding is `wrong`, also when the address does not answer. |
| `lsp` | Runs the language server on stdin and stdout. [cli.ts:`serve`] | |
| `fmt [--check] [files or folders]` | Formats `.rsx` files, those in `resources/rsx` if none are named. `--check` only names those that are not formatted. [cli.ts:`formatFiles`] | A file cannot be formatted, a named file or `resources/rsx` is missing, or `--check` found one that is not formatted. |
| `props [--check] [--client-dir <folder>]` | Writes `client-props.json`. `--check` only compares. The folder is `resources/js/components` if not given. [cli.ts:`writeProps`] | The folder is missing, the file is out of date with `--check`, or TypeScript found errors. |
| `help`, `--help`, `-h` | Prints the usage. | |

Any other command or option prints the usage and ends with 1. [cli.ts:`read`, `writeProps`]

**Exports of `reader.ts`**, for the Vite plugin, `init`, `doctor` and the command line:

- `describe(root, folder)` reads the components and returns a `Description`: `file`, `text`, `build`, `inputs`, `errors`. It
  writes nothing. [reader.ts:`describe`, `Description`]
- `write(description)` writes the file if it differs. `isWritten(description)` says whether it is the same.
  [reader.ts:`write`, `isWritten`]
- `componentName(file)`, `isClientFile(file)`, `allFiles(folder)` and `componentFiles(folder)` decide which files are client
  components. [reader.ts:`componentName`, `isClientFile`, `allFiles`, `componentFiles`]

**`client-props.json`** is beside the components' folder. Its keys are `note`, `format`, `build`, `inputs` and `components`.
[reader.ts:`describe`]

## Invariants

**What Rust reads too**

These are also in the table "Names shared with Rust" of [js/src/EGM.md](../EGM.md), with their places in Rust.

- The kinds of `Shape`, `FORMAT` and `hash` must match `manifest.rs` of the crate `inertia-rsc-build`. Change both.
  [reader.ts:`Shape`, `FORMAT`, `hash`]
- A client component is a `.tsx` or `.jsx` file whose name starts with a capital and has only letters, digits and `_`.
  Folders that start with `_` or `.` do not count. `lib.rs` of that crate has the same rule.
  [reader.ts:`componentName`, `isClientFile`]
- Hashes are of texts with `\n` line ends, and paths have `/`. So the file is the same on Windows. `build` is the hash of
  the components only. [reader.ts:`describe`]
- `server/app-routes.d.ts` is not read as a declaration of the app. It is made from a build, and the build needs these props.
  A component that imports it does depend on it, and then each new page makes the list of props out of date.
  [reader.ts:`ADDRESSES`]

**How types are read**

- A type that Rust cannot send is `unsupported`, with a reason. Examples are `Date`, `Map`, a `Promise` inside an object,
  and an object that contains itself. [reader.ts:`NOT_SENDABLE`, `CONTAINS_ITSELF`]
- An object type of the app is checked field by field, so only declared fields are sent. A type from a package, a tuple, and a union of different
  kinds are `json`: Rust sends all that the value has. [reader.ts:`Reader`]
- Two different object types may not have one name. The component gets an `error`. [reader.ts:`Clash`]
- A function prop must return nothing, something of any type, or something to wait for. [reader.ts:`Reader`]
- `allowJs`, `strictNullChecks` and `noEmit` go after the options of the app's `tsconfig.json`. [reader.ts:`describe`]
- An error of TypeScript does not stop `describe`. It is in `errors`, and the component is `unchecked`. The caller decides.
  [reader.ts:`describe`]

**The command line**

- `lsp` is the one command that must not be followed by `process.exit`. [cli.ts:`serve`]
- `setUp` installs the exact versions in `peerDependencies`, because the decoder must be of the version of React. The lock
  file decides between pnpm, yarn, bun and npm. [cli.ts:`setUp`]
- `props` writes the file first, and then fails on errors of TypeScript. [cli.ts:`writeProps`]
- `fmt` looks for missing names before it changes a file. One file that cannot be read as `.rsx` does not stop the others.
  [cli.ts:`formatFiles`]
- The built `cli.js` finds `package.json` three folders up. The editors and the `bin` name its path too.
  [cli.ts:`ownPackage`; package.json:`bin`]

## Side Effects

- Importing `cli.ts` runs a command at once. Import `reader.ts` instead. [cli.ts:`positionals`]
- Writes `client-props.json`, and with `fmt` the `.rsx` files. [reader.ts:`write`; cli.ts:`formatFiles`]
- `init` and `make page` change files of the app. [cli.ts:`setUp`, `make`]
- `fmt` runs `rustfmt`, which must be installed. [cli.ts:`formatFiles`]
- `init` runs a package manager, which uses the network. [cli.ts:`setUp`]
- `init` and `upgrade` start the package manager of the app, whose lock file is in its folder, or in one above it in the same repository. [cli.ts:`install`, `manager`]
- `doctor --url` sends one request, and waits 20 seconds at most. [cli.ts:`examineApp`]
- `describe` starts the TypeScript API, and closes it in `finally`. [reader.ts:`describe`]

## Verification

- Run: `npm test` at the root of the repository. The tests are
  [props.test.mjs](../../test/props.test.mjs), [init.test.mjs](../../test/init.test.mjs),
  [make.test.mjs](../../test/make.test.mjs), [doctor.test.mjs](../../test/doctor.test.mjs), [upgrade.test.mjs](../../test/upgrade.test.mjs) and
  [format.test.mjs](../../test/format.test.mjs).
