# Scripts

## Overview

Tools for those who work on this library: run all tests, prove that the browser checks can fail, look for new versions,
and plan a sprint. They are not part of the library itself. A source in brackets is `file:symbol`, and a file without a
folder is in this one.

## Interface

| Command | What it does | Exit code | Who runs it |
| --- | --- | --- | --- |
| `scripts/test.sh [full] [post]` | Runs the tests here, one browser run at a time. `full` adds development mode, WebKit, Firefox, `tests/fresh-app`, `tests/readme` and `tests/registry`. `post` records the result on GitHub. [test.sh:`SET`, `POST`] | 0: all passed. 1: a test failed, or the run stopped early. 2: unknown word, another run has the lock, or `post` without a clean, pushed commit. 130: interrupted. | You |
| `node scripts/checks-can-fail.mjs [word]` | Takes one piece of code away, runs the browser checks of an app, and wants the check for that piece to fail. Then the same check must pass with the whole code. `word` picks the pieces whose app or check contains it. [checks-can-fail.mjs:`main`] | 0: every chosen check can fail. 1: one cannot, or an error. 130: interrupted. | You, and the job `checks` in `versions.yml` |
| `node scripts/example-packages.mjs` | Installs the packages of `examples/venues` if `inertia-rsc` is missing there. [example-packages.mjs:`folder`] | That of `npm ci`, or 0 if there is nothing to do. | `npm test`, `tests.yml`, `deploy/check.sh`, and the `run.sh` of most examples and tests |
| `node scripts/new-versions.mjs` | Prints `ok` or `NEW` for each npm peer dependency, `laravel-rust` and `takumi`. [new-versions.mjs:`found`] | 1: a newest version is not accepted, or a request failed. | The job `accepted` in `versions.yml` |
| `node scripts/nextjs-pages.mjs` | Compares `docs/nextjs-audit.md` with the page list of Next.js. [nextjs-pages.mjs:`added`, `gone`] | 1: a page is new or gone, or a request failed. | The job `nextjs` in `versions.yml` |
| `scripts/old-browsers.sh chromium\|firefox` | Installs Chromium 112 or Firefox 113 in `target/old-browsers`, with the older Playwright that brings it. With `OLDEST=true` the checks run in that browser and in no other, and leave out what it or Playwright cannot do there. [old-browsers.sh:`PLAYWRIGHT`; examples/venues/e2e/support.mjs:`launchOldest`, `isOldest`] | 0: it is there and starts. 1: it could not be fetched. 2: no browser named. Another: it does not start. | You, and the job `oldest` in `versions.yml` |
| `scripts/plan-sprint.py [--capacity N]` | Ranks the open items of the backlog and marks those for the next sprint. `N` is points of work, 8 if not given; the last item may go over it. [plan-sprint.py:`main`] | 1: `jev` failed. 2: wrong option. | You, see [SPRINTS.md](../docs/SPRINTS.md) |

The workflows are [versions.yml](../.github/workflows/versions.yml), each week or by hand, and
[tests.yml](../.github/workflows/tests.yml). Two others use only
`example-packages.mjs` from here: [container.yml](../.github/workflows/container.yml) through `deploy/check.sh` and `tests/starter/run.sh`, and
[release.yml](../.github/workflows/release.yml) through `tests/fresh-app/run.sh`. A version tag makes a release on GitHub with the packed files.
It publishes nothing to crates.io, npm or the Marketplace.

`PIECES` is the only export. Each entry names the code to take away and the check that must notice.
[checks-can-fail.mjs:`PIECES`]

## Invariants

**test.sh**

- One run at a time in a checkout: the folder `target/tests.lock` is the lock. [test.sh:`target/tests.lock`]
- `post` is only for a commit that GitHub has, with no other changes here. Whether GitHub has it is checked once, at the start.
  That nothing changed is checked at the start, before each test and before posting. [test.sh:`unchanged`, `ready`]
- A test without a result has not passed. So each test must be counted in `ASKED`; `run` and `page` do that. For a test in the
  background, raise `ASKED` yourself and call `result_of`. [test.sh:`all_passed`, `result_of`]
- Start a test that uses the ports with `page`, not `run`: it waits until they are free. [test.sh:`page`]
- It drops `MODE`, `BROWSER`, `SLOW_PARTS` and `OLDEST` from your environment, but not `SUITES`. With `SUITES` set, the gallery
  and the venues run only those suites, and a name that one of them does not have fails there. [test.sh:`unset`; examples/gallery/run.sh:`SUITES`; examples/venues/run.sh:`SUITES`]
- The list of folders in `RSX` is also in `tests.yml`. Change both. [test.sh:`RSX`; tests.yml:`fmt --check`]
- On GitHub, Firefox and WebKit come from a cache, with the packages of Ubuntu that they need. A new image of GitHub or a change of
  `examples/venues/package-lock.json` makes a new one. [tests.yml:`browser-packages`]
- It passes on `CHROME_PATH`, another browser program. `checks-can-fail.mjs` does too, and also `SLOW_PARTS`, for slow computers, but not for `loads`.
  [examples/venues/e2e/support.mjs:`CHROME_PATH`; checks-can-fail.mjs:`run`]
- It needs 8 GB of free disk. The comment at its top names what to install once. [test.sh:`ready`]

**old-browsers.sh**

- Uses the network: npm and Playwright's downloads. Writes only to `target/old-browsers`. [old-browsers.sh:`HERE`]

**checks-can-fail.mjs**

- Commit first: it refuses to start with any change, also an untracked file. Edit nothing while it runs.
  [checks-can-fail.mjs:`main`]
- `from` must be in its file exactly once, and `check` is how the name of the check starts. When you change such code
  or rename a check, change `PIECES` too. `npm test` tells you. [js/test/checks-can-fail.test.mjs:`PIECES`]
- The apps in `PIECES` and in the matrix of `versions.yml` are the same. `npm test` looks at this too.
  [js/test/checks-can-fail.test.mjs:`the weekly job runs every app that is named`]
- The whole code runs last for each group, so that this is what stays built. [checks-can-fail.mjs:`groups`]
- It does not look at the lock of `test.sh`, and both use port 8000. Do not run them together.
  [checks-can-fail.mjs:`run`]

**The others**

- `example-packages.mjs` only looks whether the package is there, not whether it is up to date.
  [example-packages.mjs:`existsSync`]
- `new-versions.mjs` reads `package.json`, `Cargo.toml` and `rust-toolchain.toml` as text or JSON. It skips crate versions
  that are withdrawn, are prereleases or need a newer Rust. [new-versions.mjs:`crates`, `rust`, `crate`]
- `nextjs-pages.mjs` needs the heading `## Every page` in the audit, and rows that start with the page in backticks. Fewer
  than 200 pages from Next.js is an error. Pages of the Pages Router do not count. [nextjs-pages.mjs:`table`, `pages`]
- `plan-sprint.py` needs the program `jev`, and `product`, `lessons` and `items` in the backlog. An open item that a
  chosen one names in `needs` comes before it, but not what that one needs. [plan-sprint.py:`ask`, `main`]

## Side Effects

**test.sh**

- Deletes and refills `target/tests`: a log for each test, and `results.txt`. [test.sh:`LOGS`, `RESULTS`]
- Runs `npm ci` here, in each example with a lock file and in the editors with a `package.json`. That replaces their
  `node_modules`. [test.sh:`folder`, `editor`]
- Builds the library and the apps, and starts their servers. It waits about 30 seconds for ports 8000, 5173, 8085
  and 13714. If one stays busy, it stops, and leaves that program alone. [test.sh:`page`]
- Uses the network: npm, crates that Cargo does not have yet, VS Code for the test of its extension, and Laravel's app from GitHub for the
  starter test and, with `full`, the README and registry tests. [tests/starter/run.sh:`git clone`; editors/vscode/test/run.mjs:`runTests`]
- **`post` writes to GitHub**, through `gh`: a commit status, `success` or `failure`, named `tests outside GitHub, quick`
  or `tests outside GitHub, full`. It posts a failure too. It posts nothing when the run stopped early or the files
  changed. [test.sh:`STATE`]
- Interrupted with Ctrl+C: it ends the npm tests that run in the background, removes the lock and posts nothing. Killed with
  `kill -9`, it leaves the lock: `rmdir target/tests.lock`. [test.sh:`trap`, `end`]

**checks-can-fail.mjs**

- **Changes source files** in `js/src`, `crates` and `examples`, one at a time, and puts each back after its run. A file that
  somebody else changed meanwhile is left as it is, with a message. [checks-can-fail.mjs:`runWithout`]
- Runs `examples/<app>/run.sh` in production mode with Chromium. That builds, can install packages, and starts servers on
  ports 8000 and 13714. `teams` has one more, for live pages, and `movies` uses 11435 for a stand-in of a language model.
  [checks-can-fail.mjs:`run`; examples/teams/run.sh:`LIVE_PORT`; examples/movies/run.sh:`OLLAMA_URL`]
- Writes logs to `target/checks-can-fail`. [checks-can-fail.mjs:`LOGS`]
- Interrupted with Ctrl+C: it puts the file back and ends the servers. What is built may still lack the piece, so use the
  `run.sh` of an example next. Killed with `kill -9`, it puts nothing back: look at `git diff`.
  [checks-can-fail.mjs:`stopWell`]

**The others**

- `example-packages.mjs` runs `npm ci` in `examples/venues`. [example-packages.mjs:`spawnSync`]
- `new-versions.mjs` asks registry.npmjs.org and crates.io. It writes no file. [new-versions.mjs:`npm`, `crate`]
- `nextjs-pages.mjs` asks nextjs.org. It writes no file. [nextjs-pages.mjs:`answer`]
- `plan-sprint.py` runs `jev` once for each open item. **This sends the product text, the lessons and the item to an
  outside service, TypeSafe.** It writes no file. [plan-sprint.py:`ask`]

## Verification

- Run: `npm test`. It tests `test.sh` with commands that do nothing, and `PIECES` against the code.
  [js/test/test-script.test.mjs, js/test/checks-can-fail.test.mjs]
- The other scripts have no tests.
