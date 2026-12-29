# Server components for Inertia in Laravel Rust

*   **Author:** AhmedElBanna80
*   **Status:** Implemented as version 1.13.0. The first design was approved on 2026-12-26.
    This revision describes what was built and waits for the author's review
*   **Date:** 2026-12-26, revised 2026-12-28

--------------------------------------------------------------------------------

## Overview

This is a library for developers who build apps with Laravel Rust 0.7 and Inertia with
React. It lets them write part of an Inertia page as a **server component**: markup in
an `.rsx` file, where the code inside `{ }` is Rust. Rust renders that markup on the
server, next to the data. Interactive parts stay ordinary React **client components**
in `.tsx` files, bundled by Vite, and can be placed inside the server-rendered markup.

The library adds to Inertia and changes nothing in it. An Inertia page stays a `.tsx`
file. The server-rendered part arrives as one more page prop, and the page places it
with an `<Rsc>` component. Forms, validation, CSRF protection, deferred props and
Inertia's server rendering keep working as before.

It follows the Next.js model, so a developer who knows Next.js has little to learn:

*   `<Suspense>` shows its fallback at once, and each slow part follows as HTML.
*   A **server action** is a Rust function that a form or a client component calls.
*   `#[use_cache]` keeps the result of a function or component, and tags expire it.
*   `#[stored_page]` makes a page once for everyone, with room for the visitor.
*   Navigation, pictures, Markdown and files for search engines have counterparts too.

It consists of three Rust crates and one npm package with a Vite plugin.

**What this document is for.** It explains how the parts work together and why they are
built this way. Other documents hold the rest:

| Question | Document |
|---|---|
| How do I use it? | [README](../../README.md) |
| What may an app rely on? | [interface.md](../interface.md) |
| Where is a Next.js feature? | [from-nextjs.md](../from-nextjs.md) and [nextjs-audit.md](../nextjs-audit.md) |
| What came in which version, and where did the plan change? | [ROADMAP.md](../ROADMAP.md) |
| How fast is it? | [measurements.md](../measurements.md) |
| How is it published? | [publishing.md](../publishing.md) |

The first design, with its plan for each file, is in git: commit `7db3bcf`.

## The Problem

A Laravel Rust developer who uses Inertia writes every piece of page markup as a React
component. Three things follow from that:

*   The code of every component is sent to the browser, including components that only
    show data and never react to the visitor.
*   Data is turned into props in Rust and into markup in JavaScript, in two languages
    and two files, even when the markup needs nothing but that data.
*   Nothing checks at build time that the props a Rust handler sends match what the
    React component expects.

**The solution.** Rust renders a server component into React's description format for
server content (React calls it Flight) and sends it as an ordinary Inertia prop. On a
first visit Inertia's own Node process turns it into HTML together with the client
components. In the browser `<Rsc>` decodes the same description and React takes over the
HTML. On navigation Rust alone answers with the new description. The `.rsx` compiler
checks every prop passed to a client component against that component's `.tsx` file.

## Goals

Each goal names the check that proves it. Paths under `e2e/` are in `examples/`.

| # | Goal | Proof |
|---|---|---|
| 1 | **An add-on.** Installing changes nothing else in Inertia | `tests/fresh-app/run.sh` |
| 2 | **Server components in `.rsx` files**, compiled at build time | `crates/inertia-rsc-build/tests/compile.rs` |
| 3 | **Hydration as in Next.js**: the first HTML is complete, React keeps its nodes and what was typed, without warnings | `venues/e2e/hydration.mjs` |
| 4 | **It works without the Node process** too, rendered in the browser | `venues/e2e/hydration.mjs` |
| 5 | **Rust alone answers navigation**, and client components keep their state | `venues/e2e/hydration.mjs` |
| 6 | **`<Suspense>` streams**, as HTML, each part when it is ready | `venues/e2e/streaming.mjs`, `venues/e2e/html.mjs` |
| 7 | **Props are checked at build time** for name, type and serialization, with the `.tsx` file as the source | `crates/inertia-rsc-build/tests/cases.rs`, `js/test/props.test.mjs` |
| 8 | **The output is byte for byte what React's own server writes** | `crates/inertia-rsc/tests/rust_rsc.rs` |
| 9 | **Build errors name the `.rsx` file** and what was probably meant | `crates/inertia-rsc-build/tests/cases.rs` |
| 10 | **Failures land in the right place**: Laravel's error page, or the nearest error boundary | `venues/e2e/errors.mjs` |
| 11 | **Builds that do not match are noticed** | `venues/e2e/plugin.mjs` |
| 12 | **Server actions as in Next.js**, in one request, also without JavaScript | `venues/e2e/actions.mjs`, `js/test/actions.test.mjs` |
| 13 | **Cached data, functions and components** that tags expire | `crates/inertia-rsc/tests/cache.rs`, `crates/inertia-rsc/tests/use_cache.rs`, `movies/e2e/movies.mjs` |
| 14 | **Pages that appear at once** and stay as they were | `venues/e2e/navigation.mjs`, `movies/e2e/pages.mjs` |
| 15 | **The other features of Next.js** that Laravel, Inertia or Vite do not have | `gallery/e2e/`, and the audit |
| 16 | **Nothing of a visitor is in what others get**: not in a stored page, nor in a cached result where the library can tell | `crates/inertia-rsc/tests/stored_page.rs`, `gallery/e2e/stored.mjs` |
| 17 | **A CDN never gives one visitor what is for another**, also one that ignores `Vary` | `crates/inertia-rsc/tests/stored_page.rs`, `gallery/e2e/cdn.mjs` |
| 18 | **Screen readers hear of each visit** | `js/test/announcer.test.mjs`, `gallery/e2e/instant.mjs` |
| 19 | **The gain over a plain Inertia page is measured and written down** | [measurements.md](../measurements.md) |

## Non-Goals

*   Replacing Inertia or changing any Inertia feature.
*   Next.js's file conventions (`layout.tsx`, `loading.tsx`, `error.tsx`). Pages stay
    Inertia pages, and routes stay Laravel's.
*   An `rsx!` macro. Server components stay in `.rsx` files.
*   Supervising Inertia's Node process.
*   An editor extension for `.rsx` files.
*   Frameworks other than React.

## Open Questions

*   **Publishing.** The first design waits until an app outside this repository uses the
    library. Whether that condition still holds is the author's decision, as are the
    public repository and the package names.
*   **Client components written in Rust**, compiled to JavaScript. Proposed on
    2026-12-28, not decided. For such components it would reverse the decision that the
    `.tsx` file is the source of props.
*   **Does it hold up in a real app?** Every measurement and check so far is on the
    examples in this repository and on one computer.

## Critical User Journeys (CUJs)

### CUJ 1: Add a server component to an existing page

*   **Given**: A Laravel Rust app with Inertia and React, with the library installed.
*   **When**: The developer writes a component in an `.rsx` file, renders it in a handler
    as one more page prop, and places that prop with `<Rsc>`.
*   **Then**: The page shows the markup. Its code is not in the browser's scripts. Every
    other prop and Inertia feature behaves as before.

### CUJ 2: First visit

*   **Given**: A page with a slow part, and Inertia's Node process running.
*   **When**: A visitor opens it and types before the scripts have loaded.
*   **Then**: The page is there at once with a fallback. The slow part appears in its
    place as HTML when it is ready. React keeps the nodes and the typed text, and the
    console is clean.

### CUJ 3: Navigate without losing state

*   **Given**: A list with a favourite marked in a client component.
*   **When**: The visitor searches, and the page makes an Inertia visit with
    `preserveState`.
*   **Then**: One request to Rust brings the new list and then its slow parts. The
    search box keeps its focus, and the favourite stays marked.

### CUJ 4: A wrong prop stops the build

*   **Given**: A client component whose `.tsx` file declares `name: string`.
*   **When**: The developer passes an unknown prop, or a number for `name`, and builds.
*   **Then**: The build fails. An unknown prop is reported with the file, line and column.
    A wrong type is reported by the Rust compiler with the right line.

### CUJ 5: A form calls a Rust function

*   **Given**: A form with `useActionState` and the action `add_note`.
*   **When**: The visitor submits it empty, and then with a text.
*   **Then**: First Laravel's validation message shows. Then the button shows that it is
    pending, and the note is in the list when the call ends. Client components elsewhere
    keep their state. Without JavaScript the note is added too.

### CUJ 6: A change shows in what is cached

*   **Given**: A cached list of films, with the tag `movies`.
*   **When**: A visitor rates a film, and the action calls `update_tag("movies")`.
*   **Then**: The refreshed page has the new number, and so has the page of the next
    visitor. With `revalidate_tag` the next visitor still gets the old list, and the new
    one is made meanwhile.

### CUJ 7: A stored page greets its visitor

*   **Given**: A `#[stored_page]` with a greeting that calls `connection()` in a
    `<Suspense>`.
*   **When**: Someone who is signed in opens it.
*   **Then**: The stored page comes first, with the fallback of the greeting. The browser
    then asks for the visitor's own page and puts the greeting in its place.

### CUJ 8: A part fails

*   **Given**: A component that fails before anything is sent, and a slow part that fails.
*   **When**: A visitor opens each page.
*   **Then**: The first shows Laravel's error page, with details only when
    `APP_DEBUG=true`. In the second the nearest error boundary shows its fallback with an
    id that is also in Laravel's log.

### CUJ 9: Mismatched builds

*   **Given**: A Rust binary and browser scripts of different builds.
*   **When**: A visitor opens a page.
*   **Then**: The page is loaded again once. If the two still differ, `errorFallback`
    shows, and the error names both builds.

## Technical Plan (Architecture)

### Parts

| Part | What it is | Where it runs |
|---|---|---|
| `inertia-rsc` (crate) | `Rsc`, the middleware, actions, caching, stored pages, pictures, and the Flight writer | In the app |
| `inertia-rsc-macros` (crate) | `#[action]`, `#[typescript]`, `#[use_cache]`, `#[once_per_request]`, `#[stored_page]`, `CacheProps`. Used through `inertia-rsc` | At build time |
| `inertia-rsc-build` (crate) | The compiler of `.rsx` and `.mdx` files, called from `build.rs` | At build time |
| `inertia-rsc` (npm) | `<Rsc>`, the decoder, actions, built-in components, the Vite plugin and the props reader | In the browser, in Inertia's Node process, and in Vite |

All four have the same version. What they send each other is private to them.

```text
 build time     .tsx ──(Vite plugin)──> client-props.json ──┐
                .rsx, .mdx ──(inertia-rsc-build)── checks ──┴──> Rust code
                #[action] ──(debug build)──> resources/js/server/*.ts

 run time       handler ─> Rsc::render ─> ServerContent ─> Inertia's page props
                   Browser <──── Rust <────> Inertia's Node process
```

**The Flight writer** in `crates/inertia-rsc/src/rust_rsc/` is a copy of the needed part of
rust-rsc, commit `fe9ec90`, with a few additions. Its header lists them. The original is a
dependency of the venues example only, to compare the output with.

### Middleware and its order

`install!(middleware)` adds everything, in this order:

| Middleware | Where | Task |
|---|---|---|
| `FindCalls` | global | Turns a call of an action into a `GET` of its page, before routing. Takes `_rsc` off the address of a visit |
| `StoredPages` | first of `web` | Answers with a stored page before a session starts; handles draft mode |
| *the app's own `web` middleware* | `web` | Added before `install!`, so it guards actions |
| `CheckCalls` | `web` | Laravel's check for forged requests, for calls |
| `RscMiddleware` | `web` | Runs actions, prepares `Rsc`, and sends the slow parts after the page |
| Inertia's | `web` | Unchanged |

Laravel's own middleware of the `web` group, such as the session, comes after
`StoredPages` and before the app's.

### Kinds of requests

`RscMiddleware` decides once per request what can be done with slow parts. `Rsc::render`
follows that decision, and the handler does not see it.

| Kind | How it is recognized | What `render` does |
|---|---|---|
| `FirstVisit` | A `GET` without any of the below | Gives the first piece; the rest follows in the open response |
| `Lines` | `X-Inertia` and `X-Rsc-Visit` | The same, as JSON lines after the page |
| `Visit` | `X-Inertia` alone, or `HEAD` | Gives the first piece and stops the rest |
| `Stream` | `X-Rsc-Stream` | All rows, without a page |
| `Shell` | `X-Inertia` and `X-Rsc-Shell` | The first piece only, for a page fetched in advance |
| `Crawler` | A word in the `User-Agent`, from our list or `crawlers` of `install!` | Waits for everything; a part that fails is left as its fallback |
| `Complete` | A partial reload, or another method than `GET` | Waits for everything; a failure is an error |
| `Stored`, `StoredVisit` | Set by `StoredPages` | Waits for what is the same for everyone |

A component that is slow and has no `<Suspense>` around it makes the first piece wait. While Vite's
dev server runs, the content then says for what, and the browser's console shows it. The name comes
from the type of the component's future. A wait of less than 50 ms and a `#[use_cache]` function are left out, and so
is a stored page.

### The server-content value

```text
{ "$rsc": 2, "build": "9f2c41d07a3b55e1", "dev": false, "url": "/films/1",
  "params": { "film": "1" }, "flight": "0:[...]\n", "open": 1, "id": "..." }
```

| Field | Meaning |
|---|---|
| `$rsc` | Marks the value, and is the version of this format |
| `build` | The id of the client components and their props |
| `dev` | Written for React's development build |
| `url`, `params` | The address it answers, and what the route names in it, for `useParams` |
| `flight` | React's description: all of it, or the first piece |
| `open` | More rows follow, with this number |
| `shell` | The rest will not follow in this answer |
| `stored` | The same for everyone |
| `id` | Different in each response with more to come |
| `waited` | In development: what the page waited for, and how long |
| `cdn` | The app has pages that a CDN may keep |

*   It must be a top-level prop of the page. An app must not use `$rsc` as a key of its own.
*   Only values with this mark are decoded.
*   `id` is there because Inertia keeps an old prop when the new one is equal, and the
    browser would then not ask for slow parts that may have changed.

### Streaming

**First visit: one response.**

```text
Browser            Rust                                      Node (Inertia SSR)
   | GET /venues     |                                          |
   |---------------->| handler, first piece ------------------->| renders the page with
   |                 |<------------------ HTML with fallbacks --| fallbacks, keeps going
   |<----------------| the HTML, without its closing tags       |
   | page is usable  | a slow part is ready: its row ---------->|
   |                 |<------------------------- its HTML ------|
   |<----------------| a script with the row, and the HTML      |
   | in place        | ... until all are ready, closing tags    |
```

*   Each row travels as an inline script that pushes `[number, row]` to `self.__rsc`. The
    HTML of the part follows, and React's own small script moves it to its place. With a
    Content-Security-Policy the scripts carry Laravel's nonce.
*   Inertia's Node server takes one request and gives one answer. So Rust exchanges rows
    for HTML in further requests to the same address: some bring rows, one waits for HTML.
    `node.rs` and `server.tsx` are the two ends.
*   **Styles of a CSS-in-JS library** go in the `<head>`, and with each slow part before its HTML. `server.tsx`
    calls what `useServerInsertedHTML` was given each time it takes a piece of HTML.
*   Whatever goes wrong with Node, the browser has the rows and draws the parts itself.
*   The app's module scripts move to the end of the page and become `async`, because a
    module script otherwise waits for the end of the document.

**Navigation: one request.** Inertia's HTTP client is extended through the interface that
Inertia has for it. The answer is the page as Inertia made it on the first line, and a row
on each following line. Rows carry the name of their prop, because Inertia prepares props
at the same time and numbers can differ.

**A second request**, with `X-Rsc-Stream`, is made after going back to a page, after an old
prefetch, and when the app has an HTTP client of its own. The handler then runs again.
No state is kept between requests, so any server can answer.

### Server actions

`#[action]` on a Rust function makes it callable. There is no list and no route. The macro
registers it, and `resources/js/server/` gets a TypeScript file for each Rust module, with
functions to import. **Rust is the source of types for actions**, as `.tsx` is for props.

```text
POST /guest-book?_rsc_action=<id>
   FindCalls      ->  a GET of /guest-book that carries the call
   web middleware ->  session, the app's own, the check for forged requests
   RscMiddleware  ->  1. runs the action
                      2. forgets what was read once for this request
                      3. runs the page's handler
   answer: { result }, then the page, then its slow parts, one JSON line each
```

*   The page is refreshed after each action that succeeds, unless it calls
    `cx.skip_refresh()`. A call ends when the page is up to date.
*   Without JavaScript the browser posts the form, and Rust sends it back to the page.
*   Calls from one page run one at a time, in order.
*   Arguments are plain JSON, read by serde into the declared types. The library does not
    read React's own reply format, because decoding it is a large attack surface.
*   `Sealed<T>` encrypts a bound argument together with the action's id and its position, so
    a visitor can neither read it, change it, nor use it elsewhere.

**The page's own middleware does not guard its actions**, because the caller chooses the
page. An action checks for itself who is calling.

### Checking props

```text
components/*.tsx ──(props reader, TypeScript)──> client-props.json (committed)
                                                       |
build.rs:  out of date?      stop                      v
           unknown or missing prop, misspelled component, function that is no action:
                             stop, with file, line and column
           wrong type:       the generated Rust does not compile, on the same line
```

*   Every `.tsx` or `.jsx` file in the client folder and its subfolders is a client component,
    named after the file. Its name must be unique.
*   A Rust struct is copied field by field: only what the `.tsx` file declares is sent.
*   A component with a TypeScript error is a warning in the Rust build, because it may import
    an action whose file Rust has not written yet. `vite build` and `props --check` stop.
*   A tag that is almost the name of a client component stops the build with a suggestion,
    unless a function of that name is in the file or in a `use` line.

### Detecting mismatched builds

The build id is a hash of the client components' names and props. Rust and the scripts each
have it. In production the browser compares the two for every piece of content. When they
differ it loads the page once, and then shows an error that names both. While Vite's dev
server runs it is not compared, because Vite sees a new component before Rust does.

### Caching

Laravel's cache has no tags. **Each tag has two stamps in the cache, and cached data keeps
the stamps it was made with:**

| Stamp that differs | Meaning | Changed by |
|---|---|---|
| `updated` | Too old to show: make it now | `update_tag` |
| `revalidated` | Show it, and make it again in the background | `revalidate_tag` |

So one write reaches all data with a tag, in every store that Laravel has.

*   `#[use_cache]` makes the key from the function, its arguments and the running program.
    Content in the field `children` passes through: it is neither stored nor in the key.
*   What is cached inside something cached passes on its tags and the shortest time.
*   A result with the CSRF token is an error. One with the CSP nonce, or with a text from
    Laravel's context that was not passed in, is shown but not stored.
*   `#[use_cache(private)]` keeps a result for each session. `store = "..."` names another store.
*   `#[once_per_request]` has values of its own for the request and for each function that is
    being cached. Laravel's `once` would give a refreshed page what was read before the change.

### Pages made once

`#[stored_page]` marks a handler whose page is the same for everyone.

```text
GET /films/1
   StoredPages: is it stored? ── yes ──> the stored page, before any session
        | no
        v
   the app answers a request WITHOUT anything of the visitor ──> stored, then sent
        |
        v  the page has a part that waits for connection()
   Browser: shows it with fallbacks, asks again with X-Rsc-Own: 1 ──> the visitor's own page
```

*   **Nothing of the visitor is in that request**, so nothing can leak. A short list of
    headers stays, all others go, and so do cookies and the IP address.
*   **The key** has the site, the language, the path, the running program, the Vite manifest,
    and whether it is a visit. The language counts when a middleware before `web` chooses it.
*   `connection().await` marks a part as the visitor's. In a stored page it never continues,
    and the part is left out. Outside `<Suspense>` it is an error, because nothing could be shown.
*   A slow part outside `<Suspense>` is awaited first, so it is in the page.
*   Only a page with status 200 and without a failed part is kept.
*   A page of their own get: an address with a query, a crawler, a page in a `<Slot>`, a page
    after an action, and a visitor in draft mode.
*   The CSP nonce is replaced by a token when a page is stored, and by a new nonce when it is sent.
*   It expires by time, by the tags of all that is in it, and by `revalidate_path`.

**A CDN.** `#[stored_page(cdn)]` sends `s-maxage` with the time until the page is made again, and
`stale-while-revalidate` with the time after that. All other answers of such a handler are `private, no-store`.

*   **Not for a CDN** are a page with a part for the visitor, one with a CSP nonce, one that sets a cookie,
    one asked for at another site than `APP_URL`, and any answer while draft mode is on.
*   **One address, two answers.** A browser gets a document and a visit gets JSON at the same address. `Vary` says so,
    but many CDNs ignore it. So visits add `?_rsc=` with Inertia's version, as Next.js does. Only JSON at that
    address, asked for with that same version, is for a CDN. Requests for one visitor get a value that is never used again.
*   **When the browser knows.** All server content says whether the app has such pages. On a page without any, a visit
    can get the document from the CDN. It is then sent again with `_rsc`.
*   **Only the app can tell its CDN of a change.** `on_expire` calls its function with the tags that expired, which are
    also in a header of each such answer. That is why a handler has to ask for this.

**Rust cannot see that a component depends on the visitor.** Next.js finds that by itself. Here
a part without `connection()` gets the data of a guest: wrong perhaps, but never someone else's.

### Moving around

| Feature | How it works |
|---|---|
| `<Link prefetch="shell">` | Fetches the first piece in advance and shows it on a click, as an instant visit of Inertia |
| `keepPages` | Pages that were left stay in the document in React's `<Activity>`, and are refreshed on return |
| `<Slot>` and `<Link into>` | The content of another page is a prop of this one, named `content@modal`, so the browser's history has it too |
| `offline` | After a failed request it checks whether the server can be reached. If not, the request waits and is sent again. If so, the failure is an error |
| Navigation hooks | Read Inertia's page and router |
| Announcer | After a change of address, a hidden live region gets the new title, the first new heading, or the address |

### Pictures, Markdown and files

*   **`<Image>`** asks for `/_image` with a width from a fixed list. `Images` resizes the picture
    and keeps the result on disk up to a limit. Files come from `public`, others only from
    addresses the app allows. With `loader` or `imageLoader` another service makes the sizes.
*   **`ImageResponse`** draws markup without a browser, with the crate takumi.
*   **Pictures of other sites** are fetched by one function for both. It refuses addresses that
    are not public, checks each redirect, and connects to the address it has checked.
*   **`.mdx`** is turned into the source of an `.rsx` file and then compiled as one.
*   `Sitemap`, `RobotsTxt` and `WebManifest` are types that a route returns.

`Images` and `ImageResponse` are behind the crate features `images` and `og`.

### Errors

*   **Before the first bytes** `render` returns an error, and Laravel shows its error page. The
    error of a component keeps its status, so `abort(404)` is a page "not found".
*   **In a slow part** the status is already sent. The failure is logged with an id, and the
    nearest `ErrorBoundary`, or the `errorFallback` of `<Rsc>`, gets that id. A "not found" also
    gives the boundary its status, and the page `noindex`.
*   **On a stored page** the part is left out, the page is not kept, and the visitor's own page
    shows what is wrong.
*   Details reach the browser only while Vite's dev server runs, or on Laravel's page when
    `APP_DEBUG=true`.
*   `on_request_error` hears of failures in components and actions, with the route, the action and the id.

### Pinned versions

| Package | Version | Why |
|---|---|---|
| laravel-rust, laravel-rust-http | 0.7 | Before 1.0, a new minor version can change its interface; Laravel promises that a patch does not |
| react, react-dom, react-server-dom-webpack | exactly 19.3.1 | React does not promise that the Flight format stays the same |
| takumi | exactly 2.23.2 | How pictures are drawn |
| typescript (in the npm package) | exactly 7.1.2 | The props reader uses its programming interface |
| @inertiajs/react, @inertiajs/core | 3.12.0 or a later 3.x | |
| vite | 8.x | |

`laravel-rust-http` is part of laravel-rust. It is used directly in one place, to take a
visitor's IP address out of a request. React's internals are used only in `decoder.ts` and
`registry.ts`.

### Limits

The README lists [what a developer should know](../../README.md#limits). These follow from the design:

*   An action that redirects takes a second request for the new page.
*   A stored page with a part for the visitor takes a second request, where Next.js has one answer.
*   With several Node processes behind one address, slow parts may reach one that did not render
    the page. The browser then draws them.
*   Server content is larger than the values in it. For a long table of plain values an ordinary
    Inertia page is smaller and faster.

--------------------------------------------------------------------------------

## Alternatives Considered

Taken from the "Alternatives Weighed" section of `concepts_brief.md` and from the
choices made on 2026-12-26. "Rejected by author" marks a decision the author made;
"Deferred by author" marks one postponed past the first version. They are kept as they were written for the first
design. **Since then** says what became of one.

### Alternative A: Rust writes the HTML itself, with no Node process

*   **Pros**: No JavaScript runtime on the server, which the original brief asked for.
    One process to deploy.
*   **Cons**: It stands beside Inertia instead of extending it. A browser measurement
    on this design showed client components missing from the first HTML and text typed
    before React started being lost.
*   **Reason for Rejection**: Rejected by author: the library must extend Inertia in
    Laravel Rust, and a Node process in production is acceptable.

### Alternative B: An `rsx!` macro inside ordinary `.rs` files

*   **Pros**: Compiler errors name the right file and column. Editors understand the
    Rust code. No build script.
*   **Cons**: Text such as `Don't` has to be written in quotes, so the markup is no
    longer plain JSX.
*   **Reason for Rejection**: Rejected by author: server components stay in separate
    `.rsx` files.

### Alternative C: Streaming HTML for slow parts, exactly as Next.js does

Node would receive each later row from Rust and send finished HTML for it.

*   **Pros**: Slow parts are in the HTML, so a visitor without JavaScript and a search
    engine see them. React adopts the fallbacks instead of drawing them again, and
    reports nothing.
*   **Cons**: Inertia's Node rendering answers one request with one complete document.
    This needs that part of Inertia replaced with a rendering service of the library's
    own, in both the Rust crate and the Node entry.
*   **Reason for Rejection**: Rejected by author for the first version: Inertia stays
    unchanged. The chosen design gives the same behaviour on screen, and its four
    differences were accepted.
*   **Since then**: Version 0.8 has streamed HTML. Inertia's part is extended, not replaced: Rust
    exchanges rows for HTML with Inertia's own Node server.

### Alternative D: `<Suspense>` that sends its fallbacks first and all content in a second request

The first request sends each fallback in place of its content; an Inertia deferred
prop brings the complete page.

*   **Pros**: Uses only Inertia's own deferred props. A prototype of it passes 20 of 20
    browser checks, and its fallbacks are adopted from the HTML.
*   **Cons**: Every slow part arrives together, when the slowest one is ready. A first
    visit is two requests. That is further from Next.js than streaming.
*   **Reason for Rejection**: Rejected by author: slow parts should appear one by one,
    as near to Next.js as possible.

### Alternative E: `<Suspense>` in `.rsx` that waits, warns, or stops the build

*   **Pros**: Nothing to build. Loading states would come from Inertia's deferred props
    alone.
*   **Cons**: A developer who knows Next.js writes `<Suspense>` and gets a blank wait,
    or a build error. Rejecting it also breaks the comparison test and the example
    page, which both use `<Suspense>`.
*   **Reason for Rejection**: Rejected by author: the learning curve for someone coming
    from Next.js should be minimal. An earlier decision to stop the build was reversed
    on 2026-12-26.

### Alternative T: Keeping the stream on the server between the two navigation requests

The Inertia visit would start the slow work and keep it; the second request would
collect its rows by an id.

*   **Pros**: The handler runs once per navigation, and no slow work is started twice.
*   **Cons**: The second request must reach the same server process, which fails
    behind a load balancer without sticky sessions. Unclaimed work has to be found and
    stopped.
*   **Reason for Rejection**: Rejected by the drafter, not yet seen by the author: the
    stream request runs the handler again, so no state is kept between requests.
*   **Since then**: Version 0.8 needs no second request in most cases: the rows follow the page in the
    same answer.

### Alternative F: No server actions, only Inertia's forms

*   **Pros**: One way to send data to the server. No new public endpoint.
*   **Cons**: A developer who knows Next.js has to learn a second model for changing
    data, and `useActionState` and `<form action={...}>` have nothing to call.
*   **Reason for Rejection**: Rejected by author on 2026-12-26, reversing an earlier
    decision: the aim is server components and actions like those of Next.js.
    Inertia's forms stay available.

### Alternative G: No type check on props, or names only

*   **Pros**: Much less code. No generated checking calls, no long generated lines,
    and shorter compiler errors.
*   **Cons**: A text passed where the `.tsx` file expects a number builds without an
    error and fails in the browser.
*   **Reason for Rejection**: Rejected by author, twice: props must be checked for
    type and for serialization.

### Alternative H: Rust as the place where client component props are defined

TypeScript types would be generated from Rust types.

*   **Pros**: No TypeScript reader, and no Node step before the Rust build.
*   **Cons**: Client components stop being ordinary React: their props would come from
    a generated file.
*   **Reason for Rejection**: Rejected by author: the `.tsx` file is the one place
    props are defined.

### Alternative I: Object props written by hand only

*   **Pros**: Already proved by the first prop-check experiment. The error points at
    code the developer wrote.
*   **Cons**: Every object is rebuilt field by field in the `.rsx` file, even when a
    Rust struct with the same fields exists.
*   **Reason for Rejection**: Rejected by author as the only way: the compiler-written
    struct copy is the main way, and the hand-written form stays as the fallback.

### Alternative J: Removing rust-rsc's wrapper around client components

Either by changing a copy of rust-rsc, or in a layer above an unmodified copy.

*   **Pros**: Slightly less text in each response.
*   **Cons**: The output no longer matches rust-rsc's hand-written builders, which the
    original brief fixes as a test. The layer above is untested. No measured cost of
    keeping the wrapper is on record.
*   **Reason for Rejection**: Rejected by author: the wrapper stays and the test stays
    as written.
*   **Since then**: The wrapper stays, except in a `<Suspense>` of the app, which has a fallback
    already.

### Alternative K: Copying rust-rsc in now, forking it, waiting for it, or writing the output writer fresh

*   **Pros**: Copying or forking removes the risk that the one-author repository
    disappears. Publishing to crates.io needs one of them, because a published crate
    cannot depend on a git commit.
*   **Cons**: Work the first version does not need while it installs from git. Writing
    fresh discards code that passes 20 of 20 compatibility cases against React.
*   **Reason for Rejection**: Rejected by author for now: rust-rsc stays a dependency
    pinned to one commit, and its files are copied in at the packaging milestone.
*   **Since then**: Version 1.0 has a copy of the part that is used.

### Alternative L: Publishing to crates.io and npm with the first version

*   **Pros**: A normal install for other developers.
*   **Cons**: Fixes names and interfaces before any app outside this repository has
    used them, and forces Alternative K immediately.
*   **Reason for Rejection**: Deferred by author: the library installs from git until
    an outside app uses it.
*   **Since then**: 1.0 to 1.10 are ready to publish, and nothing is published. The author decides.

### Alternative M: Stopping the project unless a gain over plain Inertia is measured

*   **Pros**: No time spent on a library that turns out to save nothing.
*   **Cons**: The aim is to add the capability to Inertia, and no real app drives the
    requirements.
*   **Reason for Rejection**: Rejected by author: the gain is measured and written
    down in milestone 0, and work continues whatever it shows.
*   **Since then**: The numbers are in [measurements.md](../measurements.md). For a page of rows, server
    components send more, not less.

### Alternative N: Decoding only what `<Rsc>` is handed, with two render passes in Node

*   **Pros**: No ordinary prop can ever be decoded. Server content can sit anywhere in
    the props.
*   **Cons**: Node renders each first visit twice. It fails for pages with side effects
    during rendering, and it leaves the path the prototype's browser checks proved.
*   **Reason for Rejection**: Rejected by author: each value marks itself with a
    reserved key.

### Alternative O: Rust sends a list of which props are server content

*   **Pros**: Explicit, and no reserved key inside values.
*   **Cons**: Partial reloads, deferred props and once-only props each need their own
    handling, so it is the most tied to Inertia's internals.
*   **Reason for Rejection**: Rejected by author: each value marks itself.

### Alternative P: Checking the build id only when the app starts, or at start-up as well

*   **Pros**: A wrong deployment is caught before any visitor sees it. Start-up only
    adds nothing to responses.
*   **Cons**: Fails when the built scripts are not on the same machine as the Rust app.
    Start-up only misses a browser tab left open across a deploy. Doing both means two
    mechanisms to build and test.
*   **Reason for Rejection**: Rejected by author: the build id is checked on every
    piece of content.

### Alternative Q: The Rust build runs the props reader, or the developer runs it by hand

*   **Pros**: Running it from the Rust build means the description can never be out of
    date. Running it by hand needs no Vite plugin work.
*   **Cons**: The first makes every Rust build need Node and the app's installed
    packages. The second is forgotten.
*   **Reason for Rejection**: Rejected by author: the Vite plugin runs it, its output
    is committed, and the Rust build only compares hashes.

### Alternative R: A built-in link component

*   **Pros**: A plain `<a>` in `.rsx` reloads the whole page, which a developer meets
    in the first hour.
*   **Cons**: One more interface to fix in the first version. A client component around
    Inertia's link is a few lines.
*   **Reason for Rejection**: Deferred by author: the documentation and the venues
    example show that component.
*   **Since then**: `<Link>` is built in since 0.9.

### Alternative S: Tools that hide the generated file

A command that rewrites compiler errors to name the `.rsx` file, and an editor
extension for `.rsx`.

*   **Pros**: Errors open the file the developer wrote. Editors check the Rust code
    inside `{ }`.
*   **Cons**: Two more programs to build and keep working with each Rust release.
*   **Reason for Rejection**: Deferred by author: the right line and the compiler's
    details are enough for the first version.
*   **Since then**: With `serve`, Vite shows compiler errors on the page with the line in the `.rsx`
    file. There is no editor extension.

--------------------------------------------------------------------------------

## Non-Functional Requirements

*   **Security and privacy.**
    *   All server content reaches the browser and stays in its history. A struct passed to a client
        component sends only the declared fields; markup sends what the developer puts in it.
        `Tainted<T>` is a value that cannot be sent: such code does not compile.
    *   Every action can be called by anyone, with any arguments. The library enforces the check for
        forged requests and the types. Permission is the action's own task.
    *   A stored page is made without the visitor. Cached functions are guarded only in part: the
        README lists what is not noticed.
    *   Inline scripts carry Laravel's nonce, with `<` escaped.
    *   `/_image` is open to anyone, so widths, qualities, sites, file size and disk space are limited.
*   **Performance.** Measured on version 0.9 and 1.2, on one computer: see
    [measurements.md](../measurements.md).
    *   Server content travels twice on a first visit: as HTML and as a description.
    *   The library adds about 13 kB of compressed scripts.
    *   Navigation costs Node nothing.
    *   Caching a component pays off when it reads much and shows little.
*   **Operation.**
    *   Rust, the browser scripts and the Node scripts are deployed and rolled back together.
    *   Without Node, pages are drawn in the browser, and stored pages with HTML are not kept.
    *   The `memory` cache is separate in each process. With several, use `database` or `redis`.
    *   Proxies must not buffer responses. Middleware that compresses comes before `install!`.
*   **Compatibility.** From 1.0 on, [interface.md](../interface.md) is what an app may rely on.

### Future Improvements

*   Publishing to crates.io and npm.
*   Client components written in Rust, if the author chooses it (see Open Questions).
*   Finding by itself that a part of a stored page depends on the visitor.
*   An editor extension for `.rsx` files.

--------------------------------------------------------------------------------

## Detailed Implementation

All milestones are built. [ROADMAP.md](../ROADMAP.md) lists the versions, and each change to the first
design. Two parts of the first plan were not made: `prototype-streaming/`, because its
experiments were done in the version that needed them, and `examples/fresh-install.sh`, which
became `tests/fresh-app/run.sh`.

`poc/`, `prototype-inertia-ssr/`, `prototype-prop-check/` and `PROMPT.md` stay unchanged as evidence.

### Where the code is

**`crates/inertia-rsc/src/`**

| Concern | Files |
|---|---|
| Public interface, `install!` | `lib.rs` |
| Requests and rendering | `middleware.rs`, `render.rs`, `content.rs`, `rust_rsc/` |
| Slow parts | `stream.rs`, `node.rs` |
| Actions | `call.rs`, `actions.rs`, `typescript.rs`, `sealed.rs` |
| Caching | `cache.rs`, `use_cache.rs`, `key.rs`, `once.rs` |
| Stored pages, draft mode | `stored.rs`, `draft.rs` |
| Pictures and files | `images.rs`, `og.rs`, `files.rs`, `site.rs` |
| Types that the prop check uses | `props.rs` |
| The rest | `head.rs`, `style.rs`, `after.rs`, `report.rs`, `tainted.rs` |

**`crates/inertia-rsc-build/src/`**

| Concern | Files |
|---|---|
| Finding and parsing JSX, writing Rust | `lib.rs`, `parse.rs`, `emit.rs` |
| Client components and their props | `manifest.rs`, `suggest.rs` |
| Markdown | `mdx.rs` |

**`js/src/`**

| Concern | Files |
|---|---|
| `<Rsc>` and starting the app | `rsc.tsx`, `mount.tsx`, `index.ts` |
| React's decoder | `decoder.ts`, `registry.ts`, `flight.ts`, `flight-node.ts` |
| Rows, requests | `rows.ts`, `http.ts`, `cdn.ts`, `offline.ts` |
| Node | `server.tsx`, `server-inserted.ts` |
| Actions | `actions.ts`, `action.ts`, `arguments.ts` |
| Pages at once, kept pages, slots | `shells.ts`, `pages.tsx`, `slots.tsx`, `slot-state.ts`, `transition.ts` |
| Screen readers | `announcer.ts` |
| Browser tests of an app | `playwright.ts` |
| Built-in components | `link.tsx`, `form.tsx`, `head.tsx`, `image.tsx`, `script.tsx` |
| For client components | `navigation.ts`, `dynamic.tsx`, `error-boundary.tsx`, `link-status.ts`, `web-vitals.ts` |
| Vite and the props reader | `vite.ts`, `rust.ts`, `clients.ts`, `image-loader.ts`, `props/reader.ts`, `props/cli.ts` |

Client components import some of these files while they load. Those files must not import the
rest of the package, which imports the client components. Each says so at its top.

### Verification Plan

| What | Command |
|---|---|
| Rust | `cargo test --workspace --all-features` |
| Lints | `cargo clippy --workspace --all-features --all-targets` |
| The npm package | `npm test` |
| In a browser, built scripts | `examples/venues/run.sh`, `examples/movies/run.sh`, `examples/gallery/run.sh` |
| In a browser, Vite's dev server | The same with `MODE=development` |
| A new app from the packages | `tests/fresh-app/run.sh` |
| The measurements | `examples/venues/run.sh measure` |
| New pages in Next.js's documentation | `node scripts/nextjs-pages.mjs` |

**State on 2026-12-28, version 1.8.0.** Everything passes, with built scripts and with Vite's dev server. Checks
that wait for a changed file, in `movies/e2e/development.mjs` and `venues/e2e/plugin.mjs`, can fail on macOS
when the system reports file changes late or not at all. No real CDN was used: `gallery/e2e/cdn.mjs` has a small
one of its own, which ignores `Vary`.

--------------------------------------------------------------------------------

*Drafted with EGM*
