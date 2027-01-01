# Drift report, 2027-01-01

The new `EGM.md` files against the code, read by four EGM codebase-details agents. No blocker. All of this was corrected in the same change.

## crates/inertia-rsc/src/EGM.md

- The message of an error reaches the browser while Vite's dev server runs, and only errors with a server status are in the log.
- Missing: an action runs before the middleware of the page's route, so that does not guard it.
- Missing: a CDN keeps a page only at an address that fits, with or without `_rsc`.
- Missing names shared with the npm package: `__rsc`, `$args`, `$form`, and the meta tag `inertia-rsc-files`.
- Smaller: the method comes before the headers in `Kind::of`; Node with several processes; `connection` in a private cached function; old data
  inside something that is being cached; GIFs; locks, counts and session keys; files that are removed; `rsc_draft` is read too; what an export refuses.

## crates/inertia-rsc/EGM.md, crates/EGM.md

No drift detected.

## crates/inertia-rsc/src/rust_rsc/EGM.md

- Missing: a `style` that is a text becomes an object on an HTML element.
- The list of changes in `mod.rs` left out `timed`, `on_client` and `crate::stored::part`.

## crates/inertia-rsc-build/src/EGM.md

- `reader.ts` must find the same components, not the same `.rsx` files.
- A `Result` in a `<Suspense>` works only when one `{...}` is its only child.
- A server component without attributes and content is called without arguments.
- Smaller: the line of `key` and `ssrFallback`; joined lines of text; the tags of `<Head>`; texts checked when the page is made; tags in code;
  which addresses `check_links!` gets.

## crates/inertia-rsc-build/EGM.md

- The test only looks whether `client-props.json` is up to date. It does not write it.

## crates/inertia-rsc-macros/src/EGM.md

- A reference inside another type, such as `Option<&str>`, is not seen.

## crates/inertia-rsc-macros/EGM.md

No drift detected.

## js/src/EGM.md

- `flight.ts` and `flight-node.ts` import React's decoder too.
- The number of the format is in `render.rs`. `$form`, the answer of an action and `rsx/texts.json` were missing in the table.
- An app's own HTTP client does not send slow parts and actions.
- Missing: an action can run twice with `offline`; the headers of an action; what the plugin sets for the Node build and for polling.
- Smaller: first comments; loading again once; `Date` and `undefined` as arguments; requests to Google; `ga-disable-…`; the end of a cluster.

## js/src/props/EGM.md

- Types from packages and mixed unions are `json`, so Rust does not limit their fields.
- Smaller: when `fmt` ends with 1, and that it needs `rustfmt`.

## js/EGM.md

No drift detected.

## scripts/EGM.md

- Missing: the workflow `release.yml`; downloads of crates and VS Code; port 11435 of the movie app.
- Smaller: what is checked once and what again; tests in the background; needs of needs; `CHROME_PATH` and `SLOW_PARTS`.

## editors/zed/EGM.md

- `npm run try` saves `main.rs` of the movie app again.

## editors/EGM.md, editors/vscode/EGM.md, editors/zed/src/EGM.md, editors/neovim/EGM.md, editors/helix/EGM.md

No drift detected.

## EGM.md

- `.egmignore` did not name `docs`.
- Missing: TypeScript files that a local debug build writes, and `tests/fresh-app`.

## Found by the reviews of the pull request

Also corrected:

- What Rust and the npm package share was in three lists, and none had all of it. The table in `js/src` has what they had, and the others
  lead to it. New in it: the names of exported files, the text of an action in the content, the id that stands for the nonce, what the generated
  TypeScript imports, the fields of an answer to an action, how the editor finds compiled files and errors, which files are components,
  and their folder.
- `scripts` said that `release.yml` uses no script from there. It uses `example-packages.mjs`, through `tests/fresh-app/run.sh`.
- `js/src` said that Node ends after 10 failures. It does not replace the last of these then, and ends when no process
  is left.
- The test read only names in square brackets, and accepted a part of a longer word. It now reads the tables too, compares whole words,
  looks for each file that is named and on both sides for the names in backticks in that table, and compares the public names of the npm package with the code.
