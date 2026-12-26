# Server components for Inertia in Laravel Rust

* **Author:** AhmedElBanna80
* **Date:** 2026-12-25

## Overview

This is a library for developers who build apps with Laravel Rust 0.5 and Inertia. It
lets them write part of an Inertia page as a **server component**: markup in an `.rsx`
file, where the code inside `{ }` is Rust. Rust renders that markup on the server, next
to the data. Interactive parts stay ordinary React **client components** in `.tsx`
files, bundled by Vite, and can be placed inside the server-rendered markup.

The library adds to Inertia and changes nothing in it. An Inertia page stays a `.tsx`
file; the server-rendered part arrives as one more prop and the page places it with an
`<Rsc>` component.

The intended value is page content written and rendered in Rust, with no component code
sent to the browser for it, inside an app that keeps every Inertia feature it already
uses. The review found that this value is not yet measured against a plain Inertia page
(see Analysis, finding 1).

## Analysis

Seven reviewers read this brief, `PROMPT.md`, the prototypes and the library sources.
All seven ran; none failed. They could read files but not run anything, so their
findings rest on source and on the results recorded in the prototype READMEs. Points
marked *(checked)* were confirmed against the code by the brief's writer; the rest are
as the reviewers reported them.

### Blockers

1. **The value over a plain Inertia page is unmeasured.** Only the component code stays
   off the browser. The app gains React's decoder for server content, a list of client
   components, and a second markup language, and on a first visit the content travels
   twice (as HTML and again inside the page data). No prototype compares this with a
   plain Inertia page. *Proposed:* build one content-heavy page both ways and compare
   JavaScript size, response size and time to interactive.
2. **Three builds can disagree unnoticed.** The Rust binary, the browser bundle and the
   Node bundle each know the client components by bare name. Inertia's asset version is
   reported to cover only Vite's manifest, so a Rust binary that names a component the
   deployed scripts lack is not detected. *Required:* one identifier covering component
   names, props and format, built into all three, checked at startup; a rule that all
   three are deployed and rolled back together.
3. **One bad value can stop the whole page.** The prototype decodes any prop shaped
   `{ flight: "..." }` *(checked)*, so an ordinary prop with a `flight` field (a travel
   app) would be decoded as server content, and the browser entry has no path for a
   failed decode *(checked)*. *Required:* a reserved, versioned shape for server
   content, decoding only of props declared as such, and a contained error path.
4. **An engineer cannot start yet.** The brief names no crate or package, no folder
   layout, and no call the handler or the page makes. *Required:* an interface sketch
   in the design document before the first milestone.
5. **Two rust-rsc decisions conflict.** `PROMPT.md` fixes "output must match rust-rsc's
   hand-written builders". The plan also removes the `<Suspense>` wrapper that rust-rsc
   puts around every client component, and removing it changes the output *(checked:
   the wrapper is in rust-rsc's builder)*. Both cannot hold. *Resolved 2026-12-26: the
   wrapper stays, see decision 9.*

### Major risks

* **The prop check can pass silently.** The prototype's reader ignores the app's
  `tsconfig.json` and never looks at TypeScript's own errors *(checked)*, so an import
  it cannot resolve is likely to become `any`, which accepts everything. Two object
  types with the same name silently use the first shape *(checked)*. A value that fails
  to serialize silently becomes `null` *(checked)*. Its hashes cover whole files, so a
  styling edit in a `.tsx` file stops the Rust build.
* **Rendering happens before Inertia knows whether the prop is wanted.** A partial
  reload that does not ask for the content still pays for it. Making server content a
  lazy prop that may fail fixes this and also gives failures a route to Laravel's error
  pages, because Inertia already fails the response when such a prop returns an error.
* **Errors.** rust-rsc turns a failure in async content into an entry in a successful
  response, and does not log it. A failure in plain handler code already reaches
  Laravel. rust-rsc's development switch controls both error detail and output format,
  so `APP_DEBUG` alone cannot drive it.
* **The decode cache in the prototype is shared and holds eight entries** *(checked)*.
  A page with nine server-content props, or two visits rendered by Node at once, can
  evict an entry that is still needed. *Required:* a cache per request in Node.
* **Response size is unmeasured.** The prototypes record times, not sizes. Inertia is
  reported to keep page props in browser history, where an oversized entry forces a
  full page load.
* **Node as a dependency at run time.** A hung Node process is reported to delay each
  first visit by up to five seconds, and an unreachable one is logged once. A first
  visit whose Node rendering fails still returns success, rendered in the browser.
  *Required:* a timeout setting, a health check, a count of fallbacks, and
  `NODE_ENV=production` for the Node process.
* **Version coupling.** The decoder relies on React internals. Exact pins mean an app
  waits for a library release to take a React fix. *Required:* one small adapter around
  those internals and a stated policy for patch releases.
* **Things a developer hits in the first hour that the brief did not list:** a plain
  `<a>` in `.rsx` reloads the whole page (there is no built-in link component); `.rsx`
  files cannot be in subfolders; no spread attributes; few HTML entities; every markup
  edit needs a Rust rebuild.
* **The misspelled-name goal has no design.** Both compilers treat an unknown
  capitalised tag as a Rust function, so nothing can tell a typo from a server
  component yet.
* **`.rsx` compiler errors point at the element's opening tag**, not at the wrong prop.

### Contradictions and ways to remove them

None of these is tested. Each names a cheap check.

| The concept wants both | Proposed way to get both | Cheap check |
|---|---|---|
| Checked object props, and passing an existing Rust struct | The `.rsx` compiler already knows the TypeScript fields, so for `venue={v}` it writes the field-by-field copy itself and Rust checks each field | Tested 2026-12-26: works, 25 of 25 checks. Adopted, decision 8 |
| A loading state at once, and content in the first HTML | Give each slow prop a time budget: finished in time, it is sent as a normal prop; otherwise it is deferred | One page with a 20 ms part and a 1,500 ms part |
| `.rsx` files, and errors that name them | Write the generated file under a fixed folder with the same name and map that folder back with the Rust compiler's path-remapping flag | Try the flag on the 16 wrong pages |
| TypeScript facts in the Rust build, and no need to run Node first | Commit the description file like a lockfile; Vite refreshes it, Rust only verifies it; ship the TypeScript reader inside the npm package so the app's TypeScript version stops mattering | Build a fresh checkout without Node |
| Client components registered in three places, and declared once | The components folder is the declaration; the Vite plugin generates the list for the browser and for Node | Delete both hand-written lists and rerun the browser checks |
| rust-rsc's proven writer, and changed behaviour | Copy rust-rsc unmodified and put the changes in a layer above it, using its error hook | One failing component and one unwrapped component |

### Ideal final result

The developer installs two packages, writes `.rsx` and `.tsx` files, and passes the
structs they already have. Client components register themselves, props are checked,
and an error opens the right file. Fast content is in the first HTML and slow content
shows a loading state. A failure reaches Laravel's normal error pages.

### Corrections made to this brief after review

* The rust-rsc code to copy is about 1,350 lines, not 1,100: the async render file is
  needed too.
* The `/slow` failure was in the prototype's own first-request step. rust-rsc's wrapper
  made it possible but did not cause it.
* "Typed text is lost before hydration" on the no-Node design was measured in this
  project with a throwaway probe that is not in the repository. `poc/README.md` itself
  records no browser test.
* Node is not required at run time. Laravel Rust has server rendering off by default,
  and the prototype's first visit works with Node stopped, rendered in the browser.

## Goals vs. Non-Goals

* **In-Scope Goals (first version, v0.1):**
  * Server components in `.rsx` files, compiled to Rust at build time.
  * Rust renders them; the result travels as an ordinary Inertia prop.
  * With Inertia's server rendering on, the first HTML contains the server content and
    the real output of client components, and React takes it over with no errors or
    warnings, keeping the existing DOM nodes and any text typed before it started.
  * Works with Inertia's server rendering off as well, rendered in the browser.
  * Navigation is an Inertia visit answered by Rust alone.
  * Client components keep their state when the server content around them changes,
    when the visit uses Inertia's `preserveState`.
  * Loading states through Inertia's deferred props and its `<Deferred>` component.
    Not yet tested.
  * Props passed from `.rsx` to a client component are checked at build time against
    the component's `.tsx` file.
  * Those props must be serializable.
  * The output matches rust-rsc's hand-written builders (fixed in `PROMPT.md`; the
    wrapper stays, so there is no conflict; see decision 9).
  * A misspelled client component name produces a clear message. Not yet designed.
  * A failure in a server component reaches Laravel Rust's error pages: details when
    `APP_DEBUG=true`, none in production. Not yet built or tested.
  * The venues example hydrates in a real browser with no React warnings.
* **Out-of-Scope Non-Goals:**
  * Replacing Inertia or changing any Inertia feature. Permanent.
  * ~~Server actions.~~ Reopened by the author on 2026-12-26, decision 16.
  * Streaming in one response. Permanent while Inertia is reused unchanged.
  * A loading component for a slow part deep inside server content. Deferred.
  * An `rsx!` macro. Rejected.
  * `<Suspense>` in `.rsx` files. Rejected by the build, with a pointer to deferred props.
  * A built-in link component. Deferred.
  * Publishing to crates.io and npm. Deferred until an outside app uses the library.
  * An editor extension for `.rsx`. Deferred.
  * A command that rewrites compiler errors to name the `.rsx` file. Deferred.

## Alternatives Weighed

* **Rust writes the HTML itself, with no Node process.** This was the starting design:
  Rust renders both the page data and the HTML. Rejected by author: the library must
  extend Inertia in Laravel Rust, not stand beside it. A browser measurement on that
  design also showed client components absent from the HTML and text typed before React
  started being lost.
* **An `rsx!` macro inside ordinary `.rs` files, in place of `.rsx` files.** It would
  make compiler errors name the right file and let editors understand the Rust code,
  and it needs no build script. Rejected by author: server components stay in separate
  `.rsx` files with plain JSX; inside a macro, text such as `Don't` would have to be
  written in quotes.
* **Streaming slow parts in the same response, as Next.js does.** Rejected by author:
  ruled out by the decision to leave Inertia unchanged, because the Inertia crate
  builds each response as one complete string.
* **Rewriting `<Suspense>` so the first request sends each fallback and a second
  request brings the content.** A prototype of this passes 20 of 20 browser checks.
  Rejected by author for the first version: it adds behaviour on top of Inertia, and
  Inertia's own deferred props already give a loading state for a whole prop.
* **Server actions (functions the browser calls on the server through React).** First
  rejected by the author, then taken back in on 2026-12-26 (decision 16): the aim is
  server components and actions like those of Next.js.
* **No check on props passed to client components.** Rejected by author: a wrong prop
  would only show up in the browser, and props must be checked and serializable.
* **Rust as the place where client component props are defined, with TypeScript types
  generated from it.** Rejected by author: client components stay ordinary React, so
  the `.tsx` file is the one place props are defined.
* **A command that rewrites compiler errors to name the `.rsx` file.** Rejected by
  author for the first version: the right line number and the compiler's details are
  enough.
* **An editor extension for `.rsx` files.** Rejected by author for the first version,
  for the same reason.
* **Depending on rust-rsc by git commit, as the proof of concept does.** Chosen by the
  author for now (decision 14), to be replaced at the packaging milestone: it blocks publishing if both packages go to crates.io
  and npm, because rust-rsc is not on crates.io (checked against the registry on
  2026-12-25) and a published crate cannot have a git dependency.
* **Waiting for rust-rsc to be published, forking it, or contributing the changes
  upstream.** Rejected by author (decision 14): rust-rsc has three commits
  and one author, the timing is not ours to set, and this design uses under half of it.
* **Writing the output writer fresh.** Rejected by author (decision 14): it
  discards code that passes 20 of 20 compatibility cases against React.

## Key Decisions & Staging for Next Steps

### Decided by the author

1. The library extends Inertia and installs as an add-on to it. Navigation requests are
   answered by Rust alone. A Node process in production is acceptable.
2. Hydration should behave as it does in Next.js: server content and client component
   output in the HTML, existing DOM nodes kept, typed text kept, no warnings.
3. Server components stay in `.rsx` files compiled at build time.
4. Loading states use Inertia's deferred props. A slow part deep inside server content
   gets no loading component of its own. `<Suspense>` written in an `.rsx` file fails
   the build with a message that points to deferred props, because its fallback would
   never show (2026-12-26; this replaces the earlier "`<Suspense>` in `.rsx` waits").
5. Type errors: the right line and the compiler's details are enough. Run-time error
   details show only in development.
6. Client component props are checked for type and for serialization, and the `.tsx`
   file is the source. Confirmed a second time on 2026-12-26, when a names-only check
   was offered and refused.
7. Existing Inertia features are reused, not rebuilt.
8. Object props use the compiler-written struct copy: an existing Rust struct is passed
   as it is and each field is checked. Writing the object by hand stays as the
   fallback. Decided 2026-12-26 after the second prop-check experiment (25 of 25).
9. rust-rsc's `<Suspense>` wrapper around each client component stays, so the output
   keeps matching rust-rsc's hand-written builders exactly and the test in `PROMPT.md`
   stays as written. Decided 2026-12-26 on this reasoning: the Inertia prototype ran on
   unmodified rust-rsc and passed every browser check with the wrapper in place; no
   reason for removing it is on record; removing it needs a changed copy or an untested
   layer. Not measured: how much text the wrapper adds to each response.
10. The gain over a plain Inertia page is measured, not used as a gate. During milestone
    0 one content-heavy page is built both ways; sizes and timings go into the
    documentation; work continues whatever they show.
11. The Vite plugin runs the TypeScript reader in development and in the build. Its
    output file is committed. The Rust build only compares hashes, so it never needs
    Node; a stale file stops the build with the command to run.
12. The library installs from git first. Publishing to crates.io and npm waits until an
    app outside this repository uses it. No date is set.
13. No built-in link component. The documentation and the venues example show a small
    client component around Inertia's link.
14. rust-rsc stays a dependency pinned to commit `fe9ec90`, unmodified, while the
    library installs from git. Its files (about 1,350 of 2,800 lines in use; MIT or
    Apache-2.0) are copied in at the packaging milestone, when publishing needs it.
    Risk accepted: rust-rsc has one author, and an install breaks if that repository
    disappears.

15. **`<Suspense>` in `.rsx` follows the Next.js model** (2026-12-26, during design
    drafting). The author asked for streaming "as near to Next.js as possible so the
    learning curve will be minimal". The fallback shows at once and each slow part
    appears as it finishes. This replaces the `<Suspense>` half of decision 4 (the
    build no longer rejects it) and reopens the alternative "Streaming slow parts in
    the same response". It also removes a contradiction found while drafting: the
    comparison test of decision 9 uses `<Suspense>`, so rejecting it would have changed
    that test. A prototype shows it can be done with Inertia unchanged; see Evidence.
    Inertia's deferred props stay available beside it.

16. **Server actions are in scope, on the Next.js model** (2026-12-26). The author asked
    for "nextjs like rsc and actions". This reverses the non-goal "Server actions",
    which was permanent unless the author reopened it. Inertia's forms stay available.
17. **Inertia's Node process is covered by documentation only.** The reviewer's timeout,
    health check and fallback count are not built. The author asked for the recommended
    option; Next.js-like behaviour does not depend on them.

Decisions 10 to 14 were proposed by the reviewer of this brief and accepted by the
author on 2026-12-26. Decision 15 changes `design_draft.md`, which is being revised.

### How the open questions were answered (2026-12-26)

The author asked for every open question to be put to Jev, a hosted model that picks
among fixed options and gives a probability for each. Jev read this brief without the
author line, in one request. It read only this brief and ran no code, so its picks
reflect how the brief framed each question.

| Question | Jev's pick (probability) | Outcome |
|---|---|---|
| Gain over a plain Inertia page | Measure first and stop if there is no gain (0.75) | Not taken: a gate contradicts the author's aim. Decision 10 |
| Match rust-rsc, or remove the wrapper | Remove it in a layer above unmodified rust-rsc (0.52) | Not taken: untested, and the wrapper has no measured cost. Decision 9 |
| How far the prop check goes | Names only, types just serializable (0.96) | Refused by the author. Decisions 6 and 8 |
| Who runs the TypeScript reader | The Vite plugin; output committed (0.83) | Taken. Decision 11 |
| `<Suspense>` in `.rsx` | Fail the build (0.95) | Taken. Decision 4 |
| When to publish | Git first (0.95) | Taken. Decision 12 |
| Built-in link component | None; document it (0.49, tied with leaving links out at 0.47) | Taken. Decision 13 |
| How to obtain rust-rsc | Copy the files in now (0.97) | Postponed to packaging, since decision 12 removed the reason. Decision 14 |

### Carried into the design document

* Blocker 2: a way for the Rust binary, the browser bundle and the Node bundle to
  detect that they disagree.
* Blocker 3: how server content is marked so an ordinary prop is never decoded, and
  what the page shows when decoding fails.
* Blocker 4: crate and package names, folder layout and an interface sketch.
* The message for a misspelled client component name.
* How npm installs a package from a git repository that also holds the Rust crates.

### Constraints found by the prototypes

* The decoder must load after the list of client components; the settings differ
  between a production build and the Vite dev server.
* Rust's development output must be used with React's development build, or React
  warns about keys.
* The reader of `.tsx` props uses TypeScript 7.1.2's interface, which differs from
  versions 5 and 6.
* `any`, `unknown`, `string | number` and `Record` accept any serializable value.
  Generic components and tuples are not understood.

### Evidence

How a request flows in the prototype:

1. The handler renders a server component to a text description of the page (React
   calls the format Flight). It names which client components go where.
2. On a first visit, Inertia's Node process turns that description back into React
   elements and writes the HTML.
3. In the browser the same description is decoded and React takes over the HTML.
4. On navigation Rust answers an Inertia visit with JSON, the browser decodes the new
   description, and React updates the page.

| Prototype | Question | Result |
|---|---|---|
| `prototype-inertia-ssr/`, page `/` | Can a Rust-rendered server component live in an Inertia page and hydrate like a Next.js page? | 21 of 21 browser checks in production mode, 19 of 19 on the Vite dev server |
| `prototype-inertia-ssr/`, page `/slow` | Can the visitor see a loading client component first and get the slow part in a second request? (The rejected `<Suspense>` rewrite.) | 20 of 20 in both modes |
| `prototype-prop-check/` | Can the build reject wrong props passed from `.rsx` to a `.tsx` client component? | 20 of 20 |
| Streaming experiment, page `/stream` (kept outside the repository, in the session's scratch folder, because the design step forbids code in the project tree) | Can `<Suspense>` in `.rsx` show fallbacks at once and each slow part as it finishes, in one response, with Inertia unchanged? | First visit: yes, one response, first bytes after 12 ms, parts at 7 distinct moments. Navigation: two requests (the Inertia visit, then one stream). 22 of 22 checks in production mode and 22 of 22 on the Vite dev server; `/slow` and `/` still pass in the same copy. Remaining differences from Next.js: slow parts arrive as data, not HTML; React reports each pending part as unfinished on the server and the page drops that report; the page script must be marked `async`; navigation runs the handler twice |
| Server actions experiment, page `/actions` (same scratch folder) | Can a Rust function be used from `<form action>` and client components, with Inertia and rust-rsc unchanged? | 18 of 19 in both modes. The failing check: a form in `.rsx` holding a `useFormStatus` button, submitted before React starts, causes a hydration mismatch that React recovers from; rust-rsc's wrapper (decision 9) is the cause |
| `prototype-prop-check/`, second experiment | Can the compiler copy an existing Rust struct field by field, with every field still checked? | 25 of 25 (the 20 above and 5 new) |

Not tested by any prototype: `<Deferred>` around server content, the error hand-off to
Laravel, a Vite plugin, forms, back and forward buttons, prefetching, several
server-content props on one page, checked props reaching a real component in a browser,
response sizes, and publishing.

### Changes to the success targets in `PROMPT.md`

* "Suspense streams" becomes "`<Deferred>` shows its fallback, then the content".
* "A type error points to the `.rsx` file" is met in a weaker form: a wrong prop name
  names the `.rsx` file, line and column; a wrong type names the generated file with
  the right line.
* "No JavaScript runtime on the server" is replaced by decision 1.

### Pinned versions

Rust 1.99.1, laravel-rust 0.5.0, inertia-laravel-rust 0.1.2, rust-rsc commit `fe9ec90`,
React and react-server-dom-webpack 19.3.1, @inertiajs/react and @inertiajs/vite 3.12.0,
Vite 8.4.6, TypeScript 7.1.2.

### Staging

No production code until the author approves the reviewed design. Then small
milestones, each with tests, with a stop for the author's review after each one. The
order proposed by review:

| # | Work | Proof |
|---|---|---|
| 0 | Four short experiments: `<Deferred>` with server content, the error hand-off, the Vite plugin's load order, and one content-heavy page built both ways (decision 10) | Browser checks pass; sizes and timings recorded |
| 1 | Runtime and compiler crates | Output matches the agreed standard; line numbers hold |
| 2 | The Rust render call and the npm `<Rsc>` component | The 21 production and 19 development browser checks |
| 3 | Vite plugin | A new component works without editing either entry file |
| 4 | Prop checking | The 20 cases, plus props arriving in a browser |
| 5 | Errors, `<Deferred>`, navigation | Debug on and off; each untested case above |
| 6 | Packaging | A fresh app installs both packages from git; rust-rsc files copied in; a publish dry run |
