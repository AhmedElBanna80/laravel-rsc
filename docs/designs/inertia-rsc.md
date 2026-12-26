# Server components for Inertia in Laravel Rust

*   **Author:** AhmedElBanna80
*   **Status:** Approved
*   **Date:** 2026-12-26

--------------------------------------------------------------------------------

## Overview

This is a library for developers who build apps with Laravel Rust 0.5 and Inertia with
React. It lets them write part of an Inertia page as a **server component**: markup in
an `.rsx` file, where the code inside `{ }` is Rust. Rust renders that markup on the
server, next to the data. Interactive parts stay ordinary React **client components**
in `.tsx` files, bundled by Vite, and can be placed inside the server-rendered markup.

The library adds to Inertia and changes nothing in it. An Inertia page stays a `.tsx`
file. The server-rendered part arrives as one more page prop, and the page places it
with an `<Rsc>` component. Forms, validation, CSRF protection, deferred props and
Inertia's server rendering keep working as they do today.

Slow parts follow the Next.js model, so a developer who knows Next.js has little to
learn: a `<Suspense>` in an `.rsx` file shows its fallback at once, and the content
replaces it as soon as it is ready. A **server action** is a Rust function that a form
or a client component calls, after which the page refreshes itself.

It ships as two packages installed from git: a Rust crate and an npm package that
contains a Vite plugin.

This document follows `concepts_brief.md`, which records 17 decisions by the author,
four throwaway prototypes and a review by seven reviewers.

## The Problem

A Laravel Rust developer who uses Inertia writes every piece of page markup as a React
component. Three things follow from that:

*   The code of every component is sent to the browser, including components that only
    show data and never react to the visitor.
*   Data is turned into props in Rust and into markup in JavaScript, in two languages
    and two files, even when the markup needs nothing but that data.
*   Nothing checks at build time that the props a Rust handler sends match what the
    React component expects.

The proof of concept in `poc/` shows that markup can be written in `.rsx` files and
compiled to Rust at build time. It is not usable as a library:

*   It stands beside Inertia instead of extending it, so an app would lose Inertia's
    features or have to run two page systems.
*   A browser measurement on its design showed that client components were missing
    from the first HTML and that text typed before React started was lost.
*   Props passed to client components are not checked.
*   A type error names a generated file, and a misspelled client component name
    produces two misleading compiler errors.

**Proposed solution.** Rust renders a server component into React's description format
for server content (React calls it Flight) and sends it as an ordinary Inertia prop.
On a first visit Inertia's existing Node process turns it into HTML together with the
client components. In the browser an `<Rsc>` component decodes the same description
and React takes over the HTML. On navigation Rust alone answers an Inertia visit with
the new description. The `.rsx` compiler checks every prop passed to a client
component against that component's `.tsx` file.

Slow parts inside `<Suspense>` are streamed. On a first visit a middleware of the
library keeps the HTML response open after Inertia has produced it and appends each
slow part as it finishes. On navigation the Inertia visit shows the fallbacks, and one
further request streams the slow parts.

Four prototypes back this. The first proved the flow in a real browser (21 of 21
checks in production mode, 19 of 19 on the Vite dev server). The second proved the
prop check (25 of 25). The third proved streaming with Inertia unchanged (22 of 22 in
both modes). The fourth proved server actions (18 of 19; the failing check is a known
limit described under "Server actions").

## Goals

These are the goals of the first version, v0.1. Each one names its proof.

1.  **Install as an add-on.** A developer adds one Rust crate and one npm package, both
    from git, to an existing Laravel Rust 0.5 app that uses Inertia with React. The
    app registers the Vite plugin and one middleware, adds a build script, and changes
    one call in its browser entry file and one in its Node entry file. Nothing else in
    Inertia changes.
    *Proof:* a fresh app installs both and shows a server component.
2.  **Server components in `.rsx` files**, compiled to Rust at build time. The code
    inside `{ }` is Rust. *Proof:* the venues example builds.
3.  **First visit with Inertia's server rendering on.** The first HTML contains the
    server content and the real output of client components. React takes it over with
    no errors or warnings, keeps the existing DOM nodes and keeps text typed before it
    started. The one exception is the fallback of a part that is still loading, which
    the browser draws again. *Proof:* the 21 production and 19 development browser checks of the
    prototype, run against the library.
4.  **First visit with server rendering off** works too, rendered in the browser.
    *Proof:* a browser check with the Node process stopped.
5.  **Navigation is answered by Rust alone**, as an Inertia visit. Client components
    keep their state when the server content around them changes and the visit uses
    Inertia's `preserveState`. *Proof:* browser checks; no request reaches Node.
6.  **`<Suspense>` in `.rsx` streams, as in Next.js.** The fallback is in the first
    bytes of the response, and each slow part replaces its fallback as soon as it is
    ready, not when the slowest one is. A first visit is one response. A navigation is
    the Inertia visit plus one streamed request. Inertia's deferred props and
    `<Deferred>` keep working beside it. *Proof:* the 22 checks of the streaming
    prototype, run against the library.
7.  **Props passed from `.rsx` to a client component are checked at build time** for
    name, type and serialization. The `.tsx` file is the source. An existing Rust
    struct can be passed as it is, and only the fields the `.tsx` file declares are
    sent. *Proof:* the 25 prototype cases, and props arriving in a real component in a
    browser.
8.  **The output matches rust-rsc's hand-written builders exactly.** *Proof:* the
    comparison test from the proof of concept, kept as written.
9.  **Clear build errors.** A wrong prop name, a missing prop, a function prop that is
    not a server action, and a misspelled client component name each stop the
    build with a message that names the `.rsx` file, line and column. A wrong type is
    reported on the right line. *Proof:* one wrong page per case.
10. **Failures are handled in the right place.** A failure before the first bytes are
    sent reaches Laravel Rust's error pages: details when `APP_DEBUG=true`, none in
    production. A failure in a streamed part comes after the status is sent, as in
    Next.js: it is logged on the server and shown by an error boundary in the page,
    with details only in development. *Proof:* a failing component and a failing slow
    part, each checked with debug on and off.
11. **A mismatch between the Rust binary, the browser scripts and the Node scripts is
    detected** instead of producing a broken page. *Proof:* a test that pairs a binary
    with scripts from a different build.
12. **Only declared server content is decoded.** An ordinary prop is never mistaken
    for server content, and a description that cannot be decoded does not blank the
    page. *Proof:* a page with a prop named like server content, and a corrupted
    description.
13. **The gain over a plain Inertia page is measured and written down.** One
    content-heavy page is built both ways; JavaScript size, response size and timings
    go into the documentation. Work continues whatever they show.
14. **The venues example hydrates in a real browser with no React warnings.**
15. **Server actions work as in Next.js.** A Rust function can be given to
    `<form action={...}>` in an `.rsx` file or passed as a prop to a client component,
    with bound arguments. React's `useActionState`, `useFormStatus` and
    `useTransition` work with it, its return value reaches the caller, and the page
    refreshes afterwards without losing client state. Laravel's session and CSRF
    protection apply to every call. *Proof:* the checks of the actions prototype, run
    against the library.

## Non-Goals

*   Replacing Inertia or changing any Inertia feature. Permanent.
*   Server actions that work without JavaScript, file uploads through an action, and
    actions defined inside a component that capture its variables. Deferred.
*   Changing Inertia's forms. They stay available beside server actions.
*   Supervising Inertia's Node process. The documentation covers its settings and how
    to notice that it is down; the library adds no code for it.
*   HTML for streamed parts. They reach the browser as data and React draws them, so
    a visitor without JavaScript sees the fallback. Deferred; it needs Inertia's Node
    rendering replaced.
*   One response for a navigation. An Inertia visit is answered with JSON that cannot
    stay open, so a navigation with slow parts is two requests. Permanent while
    Inertia is reused unchanged.
*   Next.js file conventions such as `loading.tsx`, `error.tsx` and layouts. Pages
    stay Inertia pages.
*   An `rsx!` macro. Rejected: server components stay in `.rsx` files.
*   A built-in link component. Deferred; the documentation shows a small client
    component around Inertia's link.
*   Publishing to crates.io and npm. Deferred until an app outside this repository
    uses the library.
*   Changing rust-rsc. It stays a dependency pinned to commit `fe9ec90`, unmodified,
    until the packaging milestone.
*   An editor extension for `.rsx` files. Deferred.
*   A command that rewrites compiler errors to name the `.rsx` file. Deferred.
*   Frameworks other than React, and Inertia adapters other than React.

## Open Questions

*   **Parts of the Technical Plan that no prototype has run.** Each is proved or
    changed in milestone 0:
    *   two streaming props on one page, and the single shared stream request on
        navigation;
    *   a slow part that fails after the first bytes are sent;
    *   text typed before React starts on a streaming page;
    *   the back and forward buttons on a streaming page;
    *   a failed render reaching Laravel Rust's error pages;
    *   how an action reads the session and the signed-in user, and Laravel's typed
        validation inside an action;
    *   `<Deferred>` around server content;
    *   the load order the Vite plugin sets up.
*   **A proxy or compression layer that buffers the response** defeats streaming. What
    the library can do beyond sending a "do not buffer" header is not known.
*   **Inline scripts and a strict content security policy.** The streamed parts are
    appended as inline scripts. Whether Laravel Rust offers a per-request nonce for
    them has not been checked.
*   **How TypeScript 7.1.2 reads an app's `tsconfig.json` through its programming
    interface.** The prototype passes fixed settings. To be checked when the props
    reader is built (milestone 5).

Settled since the first draft: the npm package's `package.json` sits at the repository
root. A test with npm 11.9.0 showed that a package installs from the root of a git
repository and runs its `prepare` script, and that a package in a subfolder does not.

## Critical User Journeys (CUJs)

### CUJ 1: Add a server component to an existing page

*   **Given**: A Laravel Rust 0.5 app with Inertia and React, both packages installed
    and the Vite plugin registered.
*   **When**: The developer writes a server component in an `.rsx` file, renders it in
    a handler as one more page prop, and places that prop with `<Rsc>` in the page's
    `.tsx` file.
*   **Then**: The page shows the server-rendered markup. No code for that markup is in
    the browser's scripts. Every other prop and Inertia feature on the page behaves as
    before.

### CUJ 2: First visit with server rendering on

*   **Given**: The venues page, with Inertia's server rendering on and its Node process
    running.
*   **When**: A visitor opens the page and types in the search box before the scripts
    have loaded.
*   **Then**: The first HTML already contains the venue list and the output of the
    client components. When React starts, it keeps the existing DOM nodes and the
    typed text, and the browser console shows no errors or warnings.

### CUJ 3: Navigate without losing state

*   **Given**: The venues page is open, and the visitor has marked a venue as a
    favourite in a client component.
*   **When**: The visitor types a search and the page makes an Inertia visit with
    `preserveState`.
*   **Then**: Rust alone answers with the new list. The list updates at once, with a
    fallback where a slow part is still loading; the search box keeps its focus and
    text, and the favourite stays marked. One further request streams the slow parts,
    and each replaces its fallback as it arrives.

### CUJ 4: A wrong prop stops the build

*   **Given**: A client component whose `.tsx` file declares `name: string` and
    `venue: VenueSummary`.
*   **When**: The developer passes a prop it does not declare, a number for `name`, or
    a Rust struct whose `id` field has the wrong type, and builds.
*   **Then**: The build fails. An unknown prop is reported with the `.rsx` file, line
    and column. A wrong type is reported on the right line with the Rust type and the
    TypeScript type it does not fit.

### CUJ 5: Slow content streams in

*   **Given**: A venues page whose `.rsx` file wraps each venue's reviews and the
    availability list in `<Suspense fallback={<Loading />}>`. Reviews take between half
    a second and a second and a half; availability takes a second and a half.
*   **When**: A visitor opens the page.
*   **Then**: The page appears at once with a loading component in each of those
    places, and it is usable. Each review appears when it is ready, one after another,
    and availability last, all in the one response. The developer wrote nothing beyond
    the `<Suspense>` elements.

### CUJ 6: A form calls a Rust function

*   **Given**: A guest book page with a client component whose form uses
    `useActionState` with the server action `add_note`.
*   **When**: The visitor submits it empty, then with a text.
*   **Then**: The empty form shows the message the Rust function returned. With a
    text, the button shows its pending state, the new note appears in the list, slow
    parts of the page refresh without their fallbacks flashing, and the form is
    cleared. Client components elsewhere on the page keep their state.

### CUJ 7: A server component fails

*   **Given**: A server component that fails before anything is sent, and on another
    page a slow part inside `<Suspense>` that fails.
*   **When**: A visitor opens each page.
*   **Then**: For the first, with `APP_DEBUG=true` the developer sees Laravel Rust's
    debug page with the error; in production the visitor sees Laravel Rust's error
    page and no details. For the second, the page stays, the failed part shows an
    error state in its place, and the message is visible only in development. Both
    failures are logged on the server.

### CUJ 8: Mismatched builds are noticed

*   **Given**: A deployment where the Rust binary was built from one version of the
    client components and the browser or Node scripts from another.
*   **When**: The app starts, or the first page is requested.
*   **Then**: The mismatch is reported clearly, instead of a page that fails in the
    browser with a missing component.

## Technical Plan (Architecture)

### Parts

| Part | What it is | Where it runs |
|---|---|---|
| `inertia-rsc` (Rust crate) | The `Rsc` handle and its `render` call, the streaming middleware, the `ServerContent` value, the `rsx_mod!` macro, and the types the prop check uses. Depends on rust-rsc, pinned to commit `fe9ec90` and unmodified | In the app, at run time |
| `inertia-rsc-build` (Rust crate) | The `.rsx` compiler. Called from the app's `build.rs` | At build time |
| `inertia-rsc` (npm package) | `<Rsc>`, the decoder set-up, the two entry helpers, the Vite plugin and the props reader | In the browser, in Inertia's Node process, and in Vite |

The names are working names. The compiler and the run-time crate start from the code
in `poc/` and `prototype-prop-check/`; the npm package starts from
`prototype-inertia-ssr/resources/js/rsc/`; streaming starts from the third prototype.

### What the developer writes

The sketches below show the shape of each call. They are not final code.

```text
build.rs
    inertia_rsc_build::Compiler::new("resources/rsx")      folder of .rsx files
        .client_dir("resources/js/components")             every .tsx here is a client component
        .client_props("resources/js/client-props.json")    written by the Vite plugin, committed
        .run()

where the app registers middleware
    web.append(inertia_rsc::middleware!());                before Inertia's, so it wraps it
    web.append(inertia::middleware(HandleInertiaRequests));

resources/rsx/pages.rsx
    pub fn venues_page(query: &str) -> Node {
        <main>
            <SearchBox query={query} />
            <Suspense fallback={<Loading label="Checking availability" />}>
                {availability(query).await}
            </Suspense>
        </main>
    }

a handler
    inertia_rsc::rsx_mod!(pages);
    async fn venues(rsc: Rsc, Query(search): Query<Search>) -> laravel::Result<Page> {
        let content = rsc.render(pages::venues_page(&search.q)).await?;
        Ok(inertia::render("Venues", props! { query => search.q, content => content }))
    }

vite.config.ts
    plugins: [laravel(...), inertia(...), react(), inertiaRsc({ clientDir: 'resources/js/components' })]

resources/js/pages/Venues.tsx
    export default function Venues({ query, content }: { query: string; content: ServerContent }) {
      return <Layout><Rsc content={content} /></Layout>;
    }

resources/js/app.tsx      setup({ el, App, props }) { mountWithServerContent(el, <App {...props} />, props) }
resources/js/ssr.tsx      await preloadServerContent(page.props)   before createInertiaApp(...)
```

`Rsc` is a handle for the current request, taken as a handler argument the same way
Laravel Rust's own `Inertia` handle is. The developer writes nothing for streaming
beyond the `<Suspense>` elements.

Client components are named by file stem: `components/FavoriteButton.tsx` is
`<FavoriteButton>` in an `.rsx` file. In the first version the client folder is flat
and `.rsx` files cannot be in subfolders.

### How a request flows

```text
First visit, Inertia server rendering on: ONE response

  Browser            Rust (Laravel Rust)                             Node (Inertia SSR)
     | GET /venues      |                                               |
     |----------------->| handler: rsc.render(page)                     |
     |                  |   takes the FIRST PIECE of rust-rsc's output: |
     |                  |   the page with each <Suspense> pending       |
     |                  |   leaves the rest with the request            |
     |                  | Inertia: page props as JSON ----------------->|
     |                  |                 preloadServerContent, then    |
     |                  |                 renderToString: each pending  |
     |                  |                 part comes out as its fallback|
     |                  |<----------------------------- HTML -----------|
     |                  | inertia_rsc middleware:                       |
     |<-----------------|   sends the HTML without its closing tags     |
     | fallbacks show   |   keeps the response open                     |
     | React starts     |                                               |
     |<-----------------|   <script> row for part 1 </script>   when ready
     | part 1 replaces its fallback
     |<-----------------|   <script> row for part 2 </script>   when ready
     |<-----------------|   closing tags

Navigation (Inertia visit): TWO requests, Rust only

     | GET /venues?q=x   X-Inertia: true
     |----------------->| same handler; rsc.render gives the first piece and
     |<-----------------| drops the rest; Inertia answers with JSON
     | new list shows at once, with fallbacks
     | GET /venues?q=x   X-Inertia: true, X-Rsc-Stream: 1
     |----------------->| same handler again; the middleware answers with the
     |<- - - - - - - - -| rows of every streaming prop, as they become ready
     | each part replaces its fallback
```

With server rendering off, or when the Node process is down, Rust returns the page
without HTML and `mountWithServerContent` renders it in the browser. Content without a
`<Suspense>` is complete in its first piece, and nothing stays open.

### The server-content value

Decided by the author: each value marks itself.

```text
{ "$rsc": 1, "build": "9f2c41d07a3b55e1", "dev": false, "flight": "0:[...]\n", "open": 1 }
```

*   `$rsc` is a reserved key. Its value is the format version of this library.
*   `build` is the build id (see "Detecting mismatched builds").
*   `dev` says whether Rust wrote the development form of the description.
*   `flight` is rust-rsc's output, byte for byte: all of it, or the first piece.
*   `open` is present when more rows follow. Its value numbers the streaming props of
    one page, so the rows that follow can be matched to the right prop.

Rules:

*   The entry helpers scan the **top-level** props of a page and decode every value
    that has the `$rsc` key. `<Rsc>` accepts only such a value.
*   Server content must be a top-level prop. `<Rsc>` given content that was not
    decoded beforehand during Node rendering fails with a message that says so.
*   An app must not use `$rsc` as a key in its own props. The documentation states it.
*   Decoded content is cached per page visit. In Node the cache belongs to one
    request. This replaces the prototype's shared cache of eight entries.

### Streaming `<Suspense>`

Decided by the author: `<Suspense>` follows the Next.js model. Inertia is not changed.

**In Rust**

*   `inertia_rsc::middleware!()` is registered before Inertia's, so it wraps it. It is
    a macro so that it can read the build id the app's build script produced. For each
    request it places a slot in the request, which the `Rsc` handle reads. A handler
    that asks for `Rsc` without the middleware gets an error that says so.
*   `rsc.render(node)` starts rust-rsc's stream. What it does next depends on the
    request:

    | Request | `render` returns | The remaining rows |
    |---|---|---|
    | First visit (a `GET` without `X-Inertia`) | the first piece, marked `open` | are left in the slot for the middleware |
    | Inertia visit | the first piece, marked `open` | are dropped; the slow work is cancelled |
    | Stream request (`X-Rsc-Stream`) | a placeholder | the whole stream is left in the slot |
    | Partial reload, deferred or lazy prop, or any method other than `GET` | everything, after waiting | none |

*   After the handler and Inertia have finished, the middleware looks at the slot:
    *   **First visit.** It takes Inertia's HTML, adds `async` to the module script
        tags, appends a marker script, and sends everything up to the closing
        `</body>`. It then appends one inline script per arriving row,
        `(self.__rsc = self.__rsc || []).push([n, "row"])`, where `n` is the prop's
        `open` number. When every stream has ended it sends the closing tags.
    *   **Stream request.** It discards the JSON Inertia produced and answers with the
        rows of every streaming prop, one line each: `[n, "row"]`, then `[n, null]`
        when that prop is finished. The response carries the build id in a header.
    *   **Anything else.** It passes the response through untouched.
*   The stream request runs the handler again from the start. No state is kept between
    the two requests, so any server instance can answer either one.
*   Streamed responses carry a header that asks proxies not to buffer them.

**In the browser and in Node**

*   **Node.** `preloadServerContent` decodes the first piece and leaves the decoder's
    input open. `renderToString` cannot wait, so each pending part comes out as its
    fallback.
*   **First load in the browser.** `mountWithServerContent` waits for the marker
    script (or for the document to finish), then decodes each `open` prop with an
    input that takes the rows already pushed to `self.__rsc` and every later one.
*   **React's report for pending parts.** Because Node could not wait, React treats
    each pending part as "not finished on the server", draws its fallback again, and
    reports a recoverable error (number 419 in production builds). `mountWithServerContent`
    passes React a handler that drops exactly this report on pages with `open` content
    and passes every other report on.
*   **After an Inertia visit.** `<Rsc>` shows the first piece at once. The library
    then makes one stream request for the page, feeds each prop's rows to a fresh
    decoder, and switches each `<Rsc>` to it when its first row is in. Client
    components keep their state through the switch, because the tree has the same
    shape.
*   **Back and forward.** A page restored from history has `open` content and no
    inline rows, so it is treated like a visit: one stream request.

**What the prototype measured** (six reviews taking 500 to 1,500 ms, availability
1,500 ms): first bytes after 12 ms; the page usable after about 310 ms with all seven
fallbacks showing; reviews at about 510, 810, 1,110, 1,410 and 1,710 ms; on navigation
the new list after about 30 ms.

**Differences from Next.js, accepted by the author for the first version**

1.  Streamed parts arrive as data, not HTML. A visitor without JavaScript sees the
    fallback.
2.  React's report for pending parts is dropped, and those fallbacks are drawn again.
3.  A navigation is two requests, and the handler runs twice.
4.  The middleware edits the script tags Inertia's view wrote.

The prototype handled one streaming prop per page and fetched the navigation stream
without the numbering. Several props on one page, and the shared stream request, are
untested (milestone 0).

### Server actions

Decided by the author on 2026-12-26, reversing an earlier non-goal. The model is
Next.js's; rust-rsc and Inertia are not changed.

```text
app/actions.rs
    async fn add_note(cx: ActionContext, previous: NoteState, form: NoteForm) -> laravel::Result<NoteState>
    inertia_rsc::actions!(ACTIONS: add_note, remove_note);

routes, in the `web` group
    route.post("/_rsc/action", inertia_rsc::action_handler(&ACTIONS));

pages.rsx
    <form action={action!(remove_note).bind(note.id)}> ... </form>
    <NoteForm save={action!(add_note)} />
```

**Sending the function.** An `Action` is written into the page as a marked string. A
layer above rust-rsc then replaces each marked string with React's own server
function reference and adds the row it points to. The mark is a random value per
process that never leaves the server, so page data cannot imitate it. A page without
actions is still byte for byte what rust-rsc wrote.

**Calling it.**

1.  React calls the library's `callServer`, which posts the action's name and
    arguments as plain JSON. A form's fields become an object.
2.  The route is an ordinary Laravel route in the `web` group, so the session and the
    CSRF check apply. The name is looked up in the registered list and the arguments
    are read into the Rust types the function declares.
3.  The function returns a serializable value, a redirect, or an error. A returned
    value reaches the caller. An error rejects the call, and the nearest error
    boundary shows it. Details appear only when `APP_DEBUG=true`.
4.  The library then reloads the page's props through Inertia and opens the stream
    request. The old content stays on screen until the new content is complete, so
    fallbacks do not flash.

**Security.** Every registered action can be called by anyone who can reach the
route, with any arguments, as in Next.js. Bound arguments are visible in the page and
can be changed. An action must therefore check permission and validate its input
itself; the documentation says so first. Only registered functions can be called. The
library does not implement React's own reply format, because decoding it on the server
is a large attack surface; plain JSON read by serde is used instead.

**Props.** A `.tsx` prop whose type is a function returning a promise accepts an
`Action` and nothing else. Any other function prop still stops the build. The
argument and return types are not compared between Rust and TypeScript in the first
version; wrong arguments are refused when the call arrives.

**Differences from Next.js**

1.  One action is three requests (the call, the Inertia reload, the stream), where
    Next.js needs one.
2.  A form needs JavaScript. One submitted before React has started is kept and
    replayed.
3.  No file uploads, and no actions written inside a component.
4.  Known limit: if a form written in `.rsx` contains a client component that uses
    `useFormStatus`, and the form is submitted before React has started, React reports
    a hydration mismatch for that component and draws it again. The action still runs
    once. The cause is rust-rsc's `<Suspense>` wrapper around each client component
    (decision 9). A form written inside a client component is not affected.

The prototype used a hand-written `match` in place of `actions!` and had no
`ActionContext`; both are untested (milestone 0).

### Detecting mismatched builds

Decided by the author: the build id is checked on every piece of content.

*   The props reader computes the build id: a hash of the format version, the client
    component names and each component's props. It is stored in `client-props.json`.
    File hashes are not part of it, so a styling edit does not change the id.
*   The `.rsx` compiler embeds the id in the Rust binary. The Vite plugin embeds the
    same id in the browser and Node bundles.
*   Before decoding, the scripts compare the value's `build` with their own. A stream
    response is checked the same way, through its header.
    *   **In the browser:** on a mismatch the page reloads once, to fetch current
        scripts. A marker in `sessionStorage` stops a second reload; if the ids still
        differ, `<Rsc>` shows its error state and logs both ids.
    *   **In Node:** the render fails with a logged message naming both ids. Inertia
        then returns the page without HTML and the browser renders it.
*   The same comparison is made for `dev`: development output from Rust with React's
    production build, or the reverse, logs a clear error instead of React's key
    warnings.

Rust writes development output when Vite's dev server is running, using the same
"hot file" Laravel Rust's Vite support already reads to find the dev server, because
that is exactly when the browser and Node run React's development build. Error detail
is separate and follows `APP_DEBUG`.

### Client components: one declaration

The client folder is the only declaration. The Vite plugin provides a generated module
that registers every `.tsx` file in it under its file stem:

*   in the Node bundle, every component is registered directly, so its HTML is part
    of the first response;
*   in the browser bundle, every component is registered directly by default. A
    `lazy: ['FavoriteButton']` option makes the listed components load their code only
    when a page first shows them. rust-rsc's wrapper around each client component is
    what lets React hydrate the rest of the page while such a component loads.

The npm package imports this generated module before React's decoder, inside its own
entry file. That fixes the load order by construction: the decoder reads global
functions when it loads, and the prototype depended on the app importing two files in
the right order. For a production build the plugin also tells Vite to bundle the
decoder into the Node bundle, as the prototype found necessary.

The two hand-written lists in the prototype (`app.tsx` and `ssr.tsx`) go away.

### Checking props

```text
components/*.tsx
      |  Vite plugin runs the props reader (dev server start, file change, build)
      v
client-props.json  (committed: file hashes, build id, each component's props)
      |                                   |
      v                                   v
build.rs: .rsx compiler                 Vite plugin: generated client module
  1. hashes differ -> stop: "client-props.json is out of date ... run `npx inertia-rsc props`"
  2. checks it does itself, reported with the .rsx file, line and column:
       unknown prop, missing prop, function prop that is not an action, children not taken,
       text outside a fixed set, misspelled client component
  3. generated Rust, checked by the Rust compiler on the same line:
       each value wrapped in a call that only compiles for a fitting Rust type;
       objects copied field by field from the struct the developer passed
```

*   **The reader ships inside the npm package** with its own TypeScript 7.1.2, so the
    TypeScript version the app uses does not matter.
*   **It no longer passes silently.** It reads the app's `tsconfig.json`, stops when
    TypeScript reports an error in a client component file, and stops when two object
    types share a name but differ in shape. The prototype did none of these.
*   **`npx inertia-rsc props --check`** exits with an error when the committed file is
    out of date, for use in CI.
*   **Object props use the struct copy** (decision 8). A TypeScript field `postalCode`
    is read from the Rust field `postal_code`. An object that may be absent is passed
    as an `Option`. Writing `client::Name { ... }` by hand stays as the fallback.
*   **A value that cannot be serialized is a build error**, not a `null` at run time,
    wherever the type is known. For `any` and similar types the value must implement
    `Serialize`, and a failure at run time becomes a render error (see "Errors").

Known cost, accepted in the brief: a wrong type is reported in the generated file, on
the right line, with a column that is far off.

### Misspelled names in `.rsx`

A capitalised tag that is not a client component is a server component: a Rust
function, as in the proof of concept. To catch typos, the compiler stops when such a
tag is within two edits of a client component's name and the `.rsx` file neither
defines a function of that name nor names it in a `use` line. The message suggests the
client component. Other unknown names are left to the Rust compiler, which reports
"cannot find function" on the right line.

This rule is a judgement by the drafter, not a decision from the brief. It can raise a
false alarm for a server component brought in by a wildcard `use`; importing it by
name clears it.

`<Suspense>` compiles to rust-rsc's own `suspense` builder, as in the proof of concept,
so the comparison test against hand-written builders stays as written.

### Errors

*   **Before the first bytes.** `rsc.render` returns a `Result`. When it waits for
    everything (see the table above) and any part fails or panics, the output is
    discarded, the failure is logged, and the call returns an error. A handler passes
    it on with `?`, and Laravel Rust shows its own error page: details when
    `APP_DEBUG=true`, none in production. A panic in plain handler or component code
    already reaches Laravel Rust the same way.
*   **In a streamed part.** The status is already sent. rust-rsc writes an error row
    for that part, with the message only in development output and a short id
    otherwise. The library's error hook logs the failure on the server with that id.
    In the browser the part throws inside React, and the nearest error boundary shows
    its state: one the developer placed, or the one built into `<Rsc>`, which keeps
    the rest of the page.
*   **While decoding.** A piece that cannot be decoded is contained by the error
    boundary inside `<Rsc>` and logged; in development the boundary shows the message.
*   **Stream request fails.** The fallbacks stay, the failure is logged in the browser,
    and `<Rsc>` shows its error state for the parts that never arrived.

The hand-off to Laravel Rust's error pages and a failing streamed part are untested
(milestone 0).

### Pinned versions

Rust 1.99.1, laravel-rust 0.5.0, inertia-laravel-rust 0.1.2, rust-rsc commit `fe9ec90`,
React and react-server-dom-webpack 19.3.1, @inertiajs/react and @inertiajs/vite 3.12.0,
Vite 8.4.6, TypeScript 7.1.2 (inside the npm package).

The parts of React's decoder the library relies on (the global functions it reads, and
module promises that are already fulfilled) are used in one file of the npm package,
so a React upgrade touches one place.

### Limits of the first version

A plain `<a>` in `.rsx` reloads the whole page; streamed parts are not in the HTML;
streaming needs a `GET` request and inline scripts; `.rsx` files and client components
cannot be in subfolders; no spread attributes; a markup edit needs a Rust rebuild;
generic components and tuples are not understood by the props reader.

## Alternatives Considered

Taken from the "Alternatives Weighed" section of `concepts_brief.md` and from the
choices made on 2026-12-26. "Rejected by author" marks a decision the author made;
"Deferred by author" marks one postponed past the first version.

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

### Alternative K: Copying rust-rsc in now, forking it, waiting for it, or writing the output writer fresh

*   **Pros**: Copying or forking removes the risk that the one-author repository
    disappears. Publishing to crates.io needs one of them, because a published crate
    cannot depend on a git commit.
*   **Cons**: Work the first version does not need while it installs from git. Writing
    fresh discards code that passes 20 of 20 compatibility cases against React.
*   **Reason for Rejection**: Rejected by author for now: rust-rsc stays a dependency
    pinned to one commit, and its files are copied in at the packaging milestone.

### Alternative L: Publishing to crates.io and npm with the first version

*   **Pros**: A normal install for other developers.
*   **Cons**: Fixes names and interfaces before any app outside this repository has
    used them, and forces Alternative K immediately.
*   **Reason for Rejection**: Deferred by author: the library installs from git until
    an outside app uses it.

### Alternative M: Stopping the project unless a gain over plain Inertia is measured

*   **Pros**: No time spent on a library that turns out to save nothing.
*   **Cons**: The aim is to add the capability to Inertia, and no real app drives the
    requirements.
*   **Reason for Rejection**: Rejected by author: the gain is measured and written
    down in milestone 0, and work continues whatever it shows.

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

### Alternative S: Tools that hide the generated file

A command that rewrites compiler errors to name the `.rsx` file, and an editor
extension for `.rsx`.

*   **Pros**: Errors open the file the developer wrote. Editors check the Rust code
    inside `{ }`.
*   **Cons**: Two more programs to build and keep working with each Rust release.
*   **Reason for Rejection**: Deferred by author: the right line and the compiler's
    details are enough for the first version.

--------------------------------------------------------------------------------

## Non-Functional Requirements

*   **Security and privacy.**
    *   Everything in a server-content value reaches the browser and stays in the
        browser's history with the other page props. The struct copy sends only the
        fields a client component's `.tsx` file declares; markup written in `.rsx`
        sends whatever the developer puts in it.
    *   Error details reach the browser only when `APP_DEBUG=true`. In production a
        failed render shows Laravel Rust's error page, and the cause is logged on the
        server.
    *   The decoder only ever receives values this app's own Rust code produced.
    *   Streamed parts are appended as inline scripts, with `<` escaped inside them.
        A content security policy that forbids inline scripts blocks them; support
        for a per-request nonce is an open question.
    *   Streamed parts are not in the HTML, so a search engine that does not run
        JavaScript indexes the fallback. Content that must be indexed belongs outside
        `<Suspense>`.
    *   Server actions are public endpoints. The CSRF check, the registered list and
        typed arguments are enforced by the library and Laravel; permission checks and
        validation are the action's own duty.
*   **Performance.**
    *   On a first visit with server rendering on, server content travels twice: as
        HTML and inside the page props. Response sizes have not been measured;
        milestone 0 records them for one content-heavy page (goal 13).
    *   Navigation costs no Node work. A navigation to a page with slow parts runs the
        handler twice: once for the Inertia visit and once for the stream. The first
        run starts the slow work and cancels it.
    *   Streaming holds each first-visit response open until its slowest part is
        ready. A proxy or compression layer that buffers the response makes every
        part arrive together; the library sends a "do not buffer" header and can do
        no more.
    *   The Node process is run with `NODE_ENV=production`. The prototype's Node
        process used React's development build until this was set.
    *   A markup edit needs a Rust rebuild. Any edit to a client component file, even
        a styling change, alters its hash in `client-props.json`, which also triggers a
        Rust rebuild. How long that takes has not been measured.
*   **Rollout and rollback.**
    *   The Rust binary, the browser scripts and the Node scripts are deployed and
        rolled back together. The build id turns a mismatch into one page reload and
        then a clear error, instead of a missing component.
    *   The library can be removed from one page at a time: a page that stops using
        `<Rsc>` is a plain Inertia page again.
    *   Versions are pinned exactly. An app takes a React fix when the library
        releases against it.

### Future Improvements

*   **HTML for streamed parts**, by replacing Inertia's Node rendering (Alternative C).
*   **One request per action**, by returning the refreshed page with the result, and
    **file uploads** and **forms without JavaScript**.
*   **A nonce on the inline scripts**, for apps with a strict content security policy.
*   **Errors that name the `.rsx` file** for wrong types, through the Rust compiler's
    path-remapping flag or the command of Alternative S.
*   **A built-in link component** and **subfolders** for `.rsx` files and client
    components.
*   **Publishing** to crates.io and npm, with rust-rsc's files copied in.
*   **A time budget per slow prop**: sent with the page when it finishes in time,
    deferred otherwise.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

No production code is written until the author approves this design. After approval
the work is done in the milestones below, each with its tests, and it stops for the
author's review after each one.

`poc/`, `prototype-inertia-ssr/`, `prototype-prop-check/` and `PROMPT.md` are not
changed or deleted by this plan. They stay as evidence.

### Milestones

| # | Work | Proof |
|---|---|---|
| 0 | Experiments on the untested parts, in `prototype-streaming/`. Throwaway code | Browser checks for each; results and measurements written down |
| 1 | The two Rust crates without prop checking: `.rsx` compiles, `rsx_mod!` loads it | The proof of concept's compiler tests; the comparison with hand-written builders; line numbers hold |
| 2 | `Rsc::render` without streaming, the server-content value, `<Rsc>`, the entry helpers, and the venues example | The 21 production and 19 development hydration checks |
| 3 | Streaming: the middleware, open content, inline rows, the stream request | The 22 streaming checks in both modes, plus two streaming props on one page |
| 4 | Vite plugin: generated client list, load order, build id from component names | A new component works without editing either entry file; all earlier browser checks still pass |
| 5 | Prop checking: the reader, the committed description, compiler checks, struct copy | The 25 wrong and stale cases; props arriving in a real component in a browser |
| 6 | Server actions | The actions checks in both modes; forged, unknown and mistyped calls refused |
| 7 | Errors, mismatched builds, misspelled names, `<Deferred>` | A failing component and a failing slow part with debug on and off; a binary paired with other scripts; one wrong page per message |
| 8 | Packaging and documentation | A fresh app installs both packages from git and shows a streamed page; the measurements are in the documentation |

### Target Files to Create/Modify

#### Milestone 0: experiments

##### 1. `prototype-streaming/` (Create, copied from the session's scratch folder)

*   **Type / Scope**: Throwaway prototype: a copy of `prototype-inertia-ssr/` with the
    `/stream` page. Not part of the Cargo workspace.
*   **Proposed Changes**: Brought into the repository so the experiments below have a
    home and their results stay with the code. Files that change in this milestone:
    *   `src/main.rs`: routes for each experiment below.
    *   `app/two.rsx`, `resources/js/pages/Two.tsx`: two streaming props on one page,
        rows numbered per prop, one shared stream request on navigation.
    *   `app/failing.rsx`, `resources/js/pages/Failing.tsx`: a slow part that fails; a
        component that fails before anything is sent, returned through `?`.
    *   `app/heavy.rsx`, `resources/js/pages/Heavy.tsx`, `resources/js/pages/HeavyPlain.tsx`:
        one content-heavy page written as a server component and as a plain Inertia
        page, for the measurement of goal 13.
    *   `resources/js/pages/DeferredContent.tsx`: server content inside `<Deferred>`.
    *   `vite-plugin-probe.ts`, `vite.config.ts`: a generated client list imported
        before the decoder, to prove the load order.
    *   `src/actions.rs`: an action that reads the signed-in user and uses typed
        validation, and the `actions!` macro.
    *   `e2e/experiments.mjs`: one group of checks per experiment, including typed
        text before React starts and the back and forward buttons on `/stream`.
    *   `README.md`: results, including JavaScript size, response size and timings for
        the two heavy pages.

#### Milestone 1: the Rust crates

##### 2. `Cargo.toml` (Create)

*   **Type / Scope**: Cargo workspace.
*   **Proposed Changes**: Members `crates/inertia-rsc`, `crates/inertia-rsc-build`,
    `crates/inertia-rsc-build/tests/fixture` and `examples/venues`. The prototype and
    proof-of-concept folders are excluded.

##### 3. `rust-toolchain.toml` (Create)

*   **Type / Scope**: Toolchain pin.
*   **Proposed Changes**: Rust 1.99.1, which Laravel Rust 0.5 needs.

##### 4. `crates/inertia-rsc-build/Cargo.toml` (Create)

*   **Type / Scope**: Manifest of the `.rsx` compiler crate.
*   **Proposed Changes**: Depends on `serde_json` only (added in milestone 5, for the
    props description). No dependency on rust-rsc or Laravel Rust, so build scripts
    stay fast.

##### 5. `crates/inertia-rsc-build/src/lib.rs` (Create, from `poc/compiler/src/lib.rs`)

*   **Type / Scope**: Rust library; the build-script interface.
*   **Proposed Changes**: `Compiler::new(rsx_dir)`, `.client_dir(path)`,
    `.client_props(path)` (milestone 5) and `.run()`. `run` compiles every `.rsx` file
    to a `.rs` file in `OUT_DIR`, prints the `cargo:rerun-if-changed` lines, and sets
    `INERTIA_RSC_BUILD` (the build id) for the app's compilation. Errors carry file,
    line and column.

##### 6. `crates/inertia-rsc-build/src/parse.rs` (Create, from `poc/compiler/src/parse.rs`)

*   **Type / Scope**: Rust module; splits a file into Rust text and JSX elements.
*   **Proposed Changes**: Moved unchanged. It records the line and column of each
    element and attribute; milestone 7 uses the attribute position for messages.

##### 7. `crates/inertia-rsc-build/src/emit.rs` (Create, from `poc/compiler/src/emit.rs`)

*   **Type / Scope**: Rust module; writes Rust for each element.
*   **Proposed Changes**: Milestone 1: as in the proof of concept, with every element
    starting on its own source line. `<Suspense>` becomes rust-rsc's `suspense`
    builder. Milestone 5 adds the client component checks and the checked values from
    `prototype-prop-check/compiler/src/emit.rs`. Milestone 7 adds the misspelled-name
    rule.

##### 8. `crates/inertia-rsc-build/tests/compile.rs` (Create, from `poc/compiler/tests/compile.rs`)

*   **Type / Scope**: Unit tests of the compiler's output text.
*   **Proposed Changes**: The existing cases, kept. New cases: an element that spans
    several lines keeps its line numbers; `<Suspense>` output is unchanged.

##### 9. `crates/inertia-rsc/Cargo.toml` (Create)

*   **Type / Scope**: Manifest of the run-time crate.
*   **Proposed Changes**: Depends on rust-rsc at git commit `fe9ec90`, `laravel-rust`
    `=0.5.0`, `serde`, `serde_json` and `futures`.

##### 10. `crates/inertia-rsc/src/lib.rs` (Create, from `poc/runtime/src/lib.rs`)

*   **Type / Scope**: Rust library root.
*   **Proposed Changes**: `rsx_mod!` (loads a compiled `.rsx` file as a module) and
    `child!` (turns a Rust value into a node), both moved from the proof of concept.
    Re-exports rust-rsc and `Node`. Declares the modules added in later milestones and
    the `middleware!` macro.

#### Milestone 2: rendering without streaming, and the example

##### 11. `crates/inertia-rsc/src/content.rs` (Create)

*   **Type / Scope**: Rust module; the server-content value.
*   **Proposed Changes**: `ServerContent` with the fields `$rsc` (format version),
    `build`, `dev`, `flight` and the optional `open`. It serializes to exactly the
    shape in the Technical Plan and can be used as an Inertia prop.

##### 12. `crates/inertia-rsc/src/render.rs` (Create)

*   **Type / Scope**: Rust module; the `Rsc` handle and `render`.
*   **Proposed Changes**: `Rsc` is taken from the request as a handler argument and
    fails with a clear message when the middleware is missing. `render(node)` returns
    `Result<ServerContent, RenderError>`. In this milestone it always waits for
    everything. It chooses development output when Laravel Rust's Vite support reports
    a running dev server. It registers rust-rsc's error hook; in this milestone a
    failure is logged and returned as an error.

##### 13. `crates/inertia-rsc/src/stream.rs` (Create)

*   **Type / Scope**: Rust module; the middleware.
*   **Proposed Changes**: Milestone 2: the middleware holds the build id and places
    the slot in each request. Milestone 3 adds everything under "Streaming
    `<Suspense>`": the request kinds, the HTML tail, the inline scripts with `<`
    escaped, the stream-request response, and the "do not buffer" header.

##### 14. `crates/inertia-rsc/tests/content.rs` (Create)

*   **Type / Scope**: Unit tests.
*   **Proposed Changes**: The serialized shape of `ServerContent`, with and without
    `open`; the output of `render` for a page without `<Suspense>` equals rust-rsc's
    own output for the same node.

##### 15. `package.json` (Create, at the repository root)

*   **Type / Scope**: npm package `inertia-rsc`.
*   **Proposed Changes**: It sits at the root because npm installs a git dependency
    from the root only (tested with npm 11.9.0). Exports `.` and `./vite`; a
    `inertia-rsc` command (milestone 5); `files` limited to `js/dist`; a `prepare`
    script that builds `js/src`. Peer dependencies pinned: `react`, `react-dom` and
    `react-server-dom-webpack` 19.3.1, `@inertiajs/react` 3.12.0, `vite` 8.4.6.
    Dependency: `typescript` 7.1.2, for the build and for the props reader.

##### 16. `tsconfig.json` (Create, at the repository root)

*   **Type / Scope**: TypeScript settings for building `js/src` into `js/dist`.
*   **Proposed Changes**: Strict mode, React JSX, declaration files emitted.

##### 17. `.gitignore` (Modify)

*   **Type / Scope**: Git settings.
*   **Proposed Changes**: Add `js/dist/`, which the `prepare` script produces.

##### 18. `js/src/registry.ts` (Create, from `prototype-inertia-ssr/resources/js/rsc/clients.ts`)

*   **Type / Scope**: TypeScript module; the client component registry.
*   **Proposed Changes**: The stand-ins for the global functions React's decoder
    reads, `registerClientComponents` and `lazyClient`. The message for an
    unregistered component lists the registered names.

##### 19. `js/src/decoder.ts` (Create, from `prototype-inertia-ssr/resources/js/rsc/index.tsx`)

*   **Type / Scope**: TypeScript module; the only file that imports React's decoder.
*   **Proposed Changes**: Imports the registry first, then the decoder. Recognises a
    server-content value by its `$rsc` key, checks the format version, the build id
    and `dev`, and decodes. Milestone 3 adds open content: an input fed by the inline
    rows on first load, left open in Node, and replaced by the stream request after a
    visit.

##### 20. `js/src/flight-client.d.ts` (Create, from the prototype)

*   **Type / Scope**: Type declarations for the two decoder functions the library uses.
*   **Proposed Changes**: Moved, with `createFromFetch` no longer needed once the
    stream request is read line by line.

##### 21. `js/src/rsc.tsx` (Create)

*   **Type / Scope**: React component `<Rsc>` and the `ServerContent` type.
*   **Proposed Changes**: Renders decoded content inside an error boundary of its own,
    with an optional `errorFallback` prop. Milestone 3: after a visit it shows the
    first piece, then switches to the streamed tree without remounting.

##### 22. `js/src/mount.tsx` (Create)

*   **Type / Scope**: The two entry helpers.
*   **Proposed Changes**: `preloadServerContent(props)` decodes every top-level
    server-content prop. `mountWithServerContent(el, app, props)` waits for the marker
    script or the end of the document, preloads, then hydrates when the element has
    HTML and renders otherwise. It passes React the handler that drops the report for
    pending parts on pages with open content (milestone 3).

##### 23. `js/src/index.ts` (Create)

*   **Type / Scope**: Public entry of the npm package.
*   **Proposed Changes**: Exports `Rsc`, `ServerContent`, `preloadServerContent`,
    `mountWithServerContent`, `registerClientComponents` and `lazyClient`.

##### 24. `examples/venues/` (Create, from `prototype-inertia-ssr/` and `poc/example/`)

*   **Type / Scope**: The venues example app and the browser checks.
*   **Proposed Changes**:
    *   `Cargo.toml`, `build.rs`, `.env.example`, `package.json`, `tsconfig.json`,
        `vite.config.ts`, `resources/views/app.html`, `resources/css/app.css`: the app's
        set-up. `package.json` takes the library from `file:../..`.
    *   `src/main.rs`, `src/data.rs`: the venues handler using `Rsc`, and its data.
    *   `resources/rsx/pages.rsx`: the venues page from the proof of concept, with its
        `<Suspense>` parts.
    *   `src/handwritten.rs` and the test in `src/main.rs`: the same page built with
        rust-rsc's builders by hand, and the test that both outputs are equal. Moved
        from the proof of concept unchanged.
    *   `resources/js/app.tsx`, `resources/js/ssr.tsx`, `resources/js/pages/Venues.tsx`,
        `resources/js/components/SearchBox.tsx`, `FavoriteButton.tsx`, `Loading.tsx`,
        `NavLink.tsx`: entries, page and client components. `NavLink.tsx` is the small
        component around Inertia's link that the documentation points to.
    *   `e2e/hydration.mjs` (from `verify.mjs`), `run.sh` (from `prototype.sh`): the
        hydration checks and the script that builds, starts the servers in production
        or development mode, and runs every check file.

#### Milestone 3: streaming

##### 25. `crates/inertia-rsc/tests/stream.rs` (Create)

*   **Type / Scope**: Tests of the middleware, using Laravel Rust's test support.
*   **Proposed Changes**: A first visit returns the HTML, then one script per row,
    then the closing tags; `<` inside a row is escaped; an Inertia visit returns JSON
    with `open` content and nothing more; a stream request returns numbered lines; a
    partial reload and a `POST` wait for everything; a response without streaming
    props passes through unchanged.

##### 26. `examples/venues/e2e/streaming.mjs` (Create, from the streaming prototype's `stream.mjs`)

*   **Type / Scope**: Browser checks.
*   **Proposed Changes**: The 22 checks, plus the checks milestone 0 added: two
    streaming props, typed text, back and forward.

(`render.rs`, `stream.rs`, `decoder.ts`, `rsc.tsx` and `mount.tsx` change in this
milestone as described under their entries.)

#### Milestone 4: the Vite plugin

##### 27. `js/src/vite.ts` (Create)

*   **Type / Scope**: Vite plugin, exported as `inertia-rsc/vite`.
*   **Proposed Changes**: Option `clientDir`, optional `lazy` list and `clientProps`
    path. Provides the generated module `virtual:inertia-rsc/clients`, which registers
    every `.tsx` file in `clientDir` by file stem: directly in the Node bundle, directly
    or lazily in the browser bundle. Makes the build id available to the scripts. For a
    production build it tells Vite to bundle React's decoder and this package into the
    Node bundle. In the dev server it regenerates the module when a file is added or
    removed. Milestone 5: it runs the props reader at start, on change and at build.

##### 28. `js/src/virtual.d.ts` (Create)

*   **Type / Scope**: Type declaration for the generated module.
*   **Proposed Changes**: So `js/src/decoder.ts` can import it.

##### 29. `examples/venues/e2e/plugin.mjs` (Create)

*   **Type / Scope**: Browser check.
*   **Proposed Changes**: A component file added to the client folder is usable from
    `.rsx` with no change to `app.tsx` or `ssr.tsx`. The hand-written lists are removed
    from both entry files in this milestone.

#### Milestone 5: prop checking

##### 30. `js/src/props/reader.ts` (Create, from `prototype-prop-check/tools/extract-props.mjs`)

*   **Type / Scope**: The TypeScript reader.
*   **Proposed Changes**: Reads each client component's props into the vocabulary of
    the prototype. New: it uses the app's `tsconfig.json`, stops on a TypeScript error
    in a client component file, stops when two object types share a name but differ,
    and writes the build id. Output: `client-props.json` with `format`, `build`,
    `inputs` (file hashes) and `components`.

##### 31. `js/src/props/cli.ts` (Create)

*   **Type / Scope**: The `inertia-rsc` command.
*   **Proposed Changes**: `inertia-rsc props` writes the description;
    `inertia-rsc props --check` exits with an error when the committed file differs.

##### 32. `js/test/reader.test.mjs` and `js/test/fixtures/` (Create)

*   **Type / Scope**: Tests of the reader, run with Node's built-in test runner.
*   **Proposed Changes**: The component shapes of the prototype (`Badge`, `Rating`,
    `VenueMap`, `VenueCard`, `Dialog`, `SortMenu`, `Tag`, `Meta`), plus `React.FC`,
    `memo`, a text `enum`, a generic component, a tuple, a TypeScript error, and two
    object types with one name.

##### 33. `crates/inertia-rsc-build/src/manifest.rs` (Create, from `prototype-prop-check/compiler/src/props.rs`)

*   **Type / Scope**: Rust module; reads `client-props.json`.
*   **Proposed Changes**: Parsing, the freshness check against file hashes, the
    generated `client` module (object types and one checking function per field), the
    field-by-field copy, and the `postalCode` to `postal_code` rule.

##### 34. `crates/inertia-rsc/src/props.rs` (Create, from `prototype-prop-check/runtime/src/lib.rs`)

*   **Type / Scope**: Rust module; the types the generated checks use.
*   **Proposed Changes**: The TypeScript stand-in types, `Accepts`, `MaybeAccepts`,
    `Prop` and `Absent`, with their compiler messages. A value of an unchecked type
    that fails to serialize becomes a render error instead of `null`.

##### 35. `crates/inertia-rsc-build/tests/fixture/` (Create, from `prototype-prop-check/example/` and `components/`)

*   **Type / Scope**: A small crate that the case tests build.
*   **Proposed Changes**: `Cargo.toml`, `build.rs`, `src/lib.rs` (the two output
    tests), `app/pages.rsx` (every correct usage), `components/*.tsx`,
    `client-props.json`, and `cases/<name>/pages.rsx` (the 21 wrong pages).

##### 36. `crates/inertia-rsc-build/tests/cases.rs` (Create, from `prototype-prop-check/tools/run-cases.mjs`)

*   **Type / Scope**: Integration test.
*   **Proposed Changes**: Builds the fixture once per wrong page and checks that the
    build fails with the expected message on the expected line; then the three
    staleness cases; then that the correct page builds again.

##### 37. `examples/venues/resources/js/client-props.json` (Create) and `examples/venues/e2e/props.mjs` (Create)

*   **Type / Scope**: The committed description for the example, and a browser check.
*   **Proposed Changes**: A page passes a Rust struct to a client component, and the
    check reads the values the component shows in the browser.

#### Milestone 6: server actions

##### 38. `crates/inertia-rsc/src/actions.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `Action` with `bind`, the `action!` and `actions!` macros,
    `ActionContext`, `action_handler`, and the layer that turns marked strings into
    React's server function references. `render.rs` and `stream.rs` pass every piece
    through that layer.

##### 39. `crates/inertia-rsc/tests/actions.rs` (Create)

*   **Type / Scope**: Tests, using Laravel Rust's test support.
*   **Proposed Changes**: The reference and its row; text that looks like a mark is
    left alone; a page without actions is unchanged; unknown names, mistyped arguments
    and a missing CSRF token are refused; a redirect; an error with debug on and off.

##### 40. `js/src/actions.ts` (Create)

*   **Type / Scope**: TypeScript module; `callServer`.
*   **Proposed Changes**: Posts the call with Laravel's `XSRF-TOKEN` cookie value,
    follows a redirect as an Inertia visit, reloads the page props, and marks the
    reload as a refresh so `<Rsc>` keeps the old content until the new is complete.
    `decoder.ts` passes it to React's decoder and caches decoded content by value
    object, since a refresh can carry an identical first piece.

##### 41. `examples/venues/e2e/actions.mjs` (Create, from the actions prototype)

*   **Type / Scope**: Browser checks.
*   **Proposed Changes**: The 19 checks. The one for the known limit asserts that the
    action runs once and the page recovers. A guest book page and its actions are
    added to the example.

(`reader.ts`, `manifest.rs`, `emit.rs` and `props.rs` learn the action prop type in
this milestone.)

#### Milestone 7: errors, mismatched builds, misspelled names, `<Deferred>`

##### 42. `crates/inertia-rsc-build/src/suggest.rs` (Create)

*   **Type / Scope**: Rust module; the misspelled-name rule.
*   **Proposed Changes**: Edit distance between names, and the check described under
    "Misspelled names in `.rsx`". One wrong page per message is added to the fixture's
    cases.

##### 43. `examples/venues/e2e/errors.mjs`, `mismatch.mjs`, `deferred.mjs` (Create)

*   **Type / Scope**: Browser checks.
*   **Proposed Changes**: A failing component and a failing slow part, with
    `APP_DEBUG` on and off; scripts built with a different build id against the same
    binary, in the browser and in Node; server content inside `<Deferred>`. The pages
    and routes they need are added to `examples/venues/`.

(`render.rs`, `rsc.tsx`, `decoder.ts` and `emit.rs` change in this milestone as
described under their entries.)

#### Milestone 8: packaging and documentation

##### 44. `README.md` (Create, at the repository root)

*   **Type / Scope**: Documentation.
*   **Proposed Changes**: Installing both packages from git; the calls a developer
    writes; `<Suspense>` and how it differs from Next.js; the link component; the
    limits of the first version; deployment (all three builds together, the Node
    process: `NODE_ENV=production`, its settings and how to notice it is down, proxies
    that buffer); server actions and their security duties; the measurements of
    goal 13.

##### 45. `crates/inertia-rsc/vendor/rust-rsc/` (Create) and `crates/inertia-rsc/Cargo.toml` (Modify)

*   **Type / Scope**: The parts of rust-rsc in use, with its licence notices and its
    compatibility tests against React.
*   **Proposed Changes**: Copied in unmodified, replacing the git dependency, so the
    crate can be published later (decision 14). The licence of this library itself is
    the author's choice and is needed before publishing, not before this milestone.

##### 46. `examples/fresh-install.sh` (Create)

*   **Type / Scope**: Test script.
*   **Proposed Changes**: Creates a new Laravel Rust app in a temporary folder,
    installs both packages from this repository by git, adds one streamed page, and
    runs one browser check. Also runs `cargo publish --dry-run` and `npm pack`.

### Verification Plan

*   **Compilation/Build**: `cargo build --workspace` with Rust 1.99.1; `npm run build`
    at the repository root.
*   **Unit Tests**: `cargo test --workspace` (compiler output, comparison with
    hand-written builders, server-content shape, middleware, wrong-page cases);
    `node --test js/test` (props reader).
*   **Static Analysis & Linting**: `cargo clippy --workspace -- -D warnings`;
    `npx tsc --noEmit`.
*   **Test Coverage Requirement**: every goal has a named test, as listed below. No
    percentage target.
*   **E2E/Integration**: `examples/venues/run.sh` in production mode and with
    `MODE=development`, in a real browser. It runs every file in `examples/venues/e2e/`.

| Goal | Proved by |
|---|---|
| 1 Install as an add-on | `examples/fresh-install.sh` |
| 2 `.rsx` files | `tests/compile.rs`; the example builds |
| 3, 4, 14 First visit, with and without server rendering | `e2e/hydration.mjs` |
| 5 Navigation by Rust alone, state kept | `e2e/hydration.mjs`, `e2e/streaming.mjs` |
| 6 `<Suspense>` streams | `tests/stream.rs`, `e2e/streaming.mjs` |
| 7 Props checked | `tests/cases.rs`, `js/test/reader.test.mjs`, `e2e/props.mjs` |
| 8 Output matches rust-rsc's builders | the comparison test in `examples/venues` |
| 9 Clear build errors | `tests/cases.rs` |
| 10 Failures handled in the right place | `e2e/errors.mjs` |
| 11 Mismatched builds detected | `e2e/mismatch.mjs` |
| 12 Only declared content decoded | `e2e/errors.mjs` (a prop named like server content; a corrupted piece) |
| 13 Gain measured | milestone 0; `README.md` |
| 15 Server actions | `tests/actions.rs`, `e2e/actions.mjs` |

--------------------------------------------------------------------------------

*Drafted with EGM*
