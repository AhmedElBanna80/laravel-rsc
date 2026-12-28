# Sprints

What comes after 1.8. Each sprint is one version on its own branch, and adds features a developer can use.
A sprint has a fixed content and no fixed length. What does not fit moves to the next one.

**A sprint is done when** its features have tests that failed first; the Rust and npm tests, all browser suites
and `tests/starter/run.sh` pass; the README, the roadmap and the audit say what is new; and someone who did not write
it has reviewed it. Merging to `master` is the author's decision each time, and so is publishing.

| Sprint | Version | Goal | Status |
|---|---|---|---|
| 1 | 1.9 | A new app starts in minutes | Under way |
| 2 | 1.10 | Writing `.rsx` is comfortable | Planned |
| 3 | 1.11 | You can see what a page does | Planned |
| 4 | 1.12 | Less data, and numbers to show it | Planned |
| 5 | 1.13 | Safe to rely on | Planned |
| 6 | 2.0 | Ready for others | Planned |

## Sprint 1 (1.9): a new app starts in minutes

- [x] Laravel Rust 0.7, and any patch of it.
- [x] `npx inertia-rsc init` sets up an existing app.
- [x] `tests/starter/run.sh`: Laravel's own starter app, installed as a stranger would.
- [x] A change to an `.rsx` file keeps the page as it is in an app with Tailwind.
- [ ] `npx inertia-rsc make page Venue`: the `.rsx` file, the Inertia page and the handler, and the route to add.
- [ ] Typed links: TypeScript checks the address of a link, and Rust that of `<Link>`, from the app's routes. First to
      find out: how Laravel Rust lists its routes for a tool.
- [ ] The tests on GitHub Actions, on Linux. They start to run once the repository is on GitHub.

**Shown by:** a new Laravel app has a server component on the screen after three commands.

## Sprint 2 (1.10): writing `.rsx` is comfortable

- [ ] An extension for VS Code: colours for `.rsx`, and closing tags.
- [ ] Errors of `.rsx` files in the editor, at the right line, as cargo reports them.
- [ ] From `<FavoriteButton>` to its `.tsx` file, and its props while you type.
- [ ] `npx inertia-rsc fmt`: one way to lay out markup, also for CI.

**Largest risk:** completing Rust code inside `.rsx` needs rust-analyzer to understand the file. That is not in this
sprint; it is tried for a limited time, and the result written down.

## Sprint 3 (1.11): you can see what a page does

- [ ] A page that must stay static: `#[stored_page(static)]` fails in a test and in development when a part depends on
      the visitor, and names the part (`ensureStatic` in Next.js).
- [ ] Request insights: a panel in development with the parts of a page, how long each took, and what came from a cache.
- [ ] `update_tag` can tell a CDN too, through a function of the app. Today the CDN keeps the old page.

**Shown by:** the slowest part of a page of the movie app is found in the panel, without reading code.

## Sprint 4 (1.12): less data, and numbers to show it

- [ ] The same page here and in Next.js, on Node and on Bun: time to answer, requests per second, memory.
      `docs/measurements.md` compares only with ordinary Inertia, and is from 0.9.
- [ ] Smaller content for repeated markup. Today 1000 rows are 413 kB, against 81 kB with ordinary Inertia
      (21 kB and 11 kB compressed).
- [ ] An action that redirects answers with the new page, in one request.
- [ ] Objects of actions are compared field by field with the types in the `.tsx` file.

**The measurement comes first.** It decides whether smaller content is worth its code.

## Sprint 5 (1.13): safe to rely on

- [ ] A security review of actions, encrypted arguments, stored pages, pictures and uploads, by someone who did not write
      them. What it finds is fixed in this sprint.
- [ ] A limit on how often an action is called, set at the action.
- [ ] Ready-made components for common outside scripts, such as analytics and maps (`@next/third-parties`), which
      wait for consent.
- [ ] The browser suites in WebKit and Firefox too. A real CDN and a real screen reader, tried by hand.
- [ ] A weekly check against new versions of Laravel Rust, Inertia, React and Vite.

## Sprint 6 (2.0): ready for others

- [ ] A real app outside this repository, used by real people. What it lacks comes before anything else here.
- [ ] A documentation site, made with the library.
- [ ] Published to crates.io and npm. **The author's steps:** [publishing.md](publishing.md).
- [ ] A decision about client components written in Rust, after a small prototype: a counter and a form.

## Not planned

Next.js's file conventions, and features of Next.js that no app here has asked for. The reasons are in
[nextjs-audit.md](nextjs-audit.md).
