# PROTOTYPE: server components inside Inertia, first HTML from Node

Throwaway code. It answers one question and is not the design. Do not build on it.
It is not committed; if it is worth keeping, put it on a throwaway branch.

## The question

Can an Inertia page in Laravel Rust 0.5 show server components that Rust renders from
`.rsx`, get its first HTML from Inertia's Node SSR process, and hydrate the way a Next.js
page does, while every later request is answered by Rust alone?

## Answer (2026-12-25)

Yes. 21 of 21 browser checks pass with the production build, and 19 of 19 against the
Vite dev server with React's development build (two checks need the standalone Node
process and are skipped there).

## Run it

```sh
./prototype.sh                    # build, run the browser checks, stop
./prototype.sh serve              # build and keep serving http://localhost:8000
MODE=development ./prototype.sh   # same checks against the Vite dev server
```

Needs Rust 1.99.1 (pinned in `rust-toolchain.toml`), Node 22 or later, and a Chromium
that Playwright can start (`CHROME_PATH` overrides the one it finds).

## How it works

1. `src/main.rs`: the handler renders `app/pages.rsx` to React's server component
   format (a string) and passes it to Inertia as a normal prop, `content`.
2. First visit: Laravel sends the page to Node (`resources/js/ssr.tsx`). Node decodes
   `content`, then renders the whole page to HTML in one pass, client components included.
3. Browser (`resources/js/app.tsx`): decodes the same `content` and hydrates.
4. Later visits are ordinary Inertia requests. Rust answers with JSON that holds a new
   `content`. Node is not involved; the checks stop the Node process to prove it.

`resources/js/rsc/` is the only new browser code: a client component registry and a
`<Rsc>` component, about 100 lines.

## What the checks show

- The first HTML contains the Rust-rendered list, the real client components and the
  content behind `<Suspense>`.
- Hydration keeps every DOM node: server components, client components and the Inertia
  page's own elements. Text typed before the JavaScript loads stays in the input.
- A search is an Inertia visit answered by Rust with the Node process stopped. The search
  box keeps its node, focus and text; a favorite that was switched on stays on; state in
  the Inertia page survives.
- No browser errors or warnings in either build.
- With Node stopped, a first visit still works: Inertia renders it in the browser.

## Problems found

- **Nothing streams.** Inertia sends each response in one piece, so the server waits for
  the slowest `<Suspense>`. The example's slowest part takes 1.5 s, and so does every
  first visit (about 1540 ms) and every search (about 1520 ms).
- **Load order is fragile.** React's decoder reads globals when it loads, so the registry
  must run first. A build and the dev server need different settings for that
  (`vite.config.ts`).
- **Rust's output mode must match React's build.** React's development build logs
  "unique key" warnings unless Rust renders with `dev(true)`. The prototype uses an
  `RSC_DEV` variable; a library must pick this up by itself.
- **Client components are listed twice**, in `app.tsx` and in `ssr.tsx`, on top of the
  file scan in `build.rs`. Three lists can drift apart.
- **The page content is sent twice on a first visit**: once as HTML and once as text for
  hydration. Next.js does the same.
- rust-rsc's HTML renderer is not used at all in this design.

## Second experiment: two-request loading (`/slow`)

**Question.** Can a visitor see a loading client component at once and get the slow part
of an `.rsx` page afterwards, without the page losing anything when the slow part joins?

**Answer (2026-12-25).** Yes, in this prototype: 20 of 20 checks pass in both modes
(`e2e/slow.mjs`, run by `./prototype.sh`). Open http://localhost:8000/slow after
`./prototype.sh serve`; add `?wait=5000` to slow the second request down.

How it works:

1. `app/slow.rsx` writes `<Suspense fallback={<Loading label="..." />}>` around each slow
   part. `Loading` is an ordinary client component (`resources/js/components/Loading.tsx`).
2. First request: `show_fallbacks` in `src/main.rs` walks the tree and puts each fallback
   where the slow content would go. The slow work is dropped before it starts. The result
   is the `content` prop. Node renders it, so the loading component is real HTML.
3. The full page is the Inertia deferred prop `loaded`. Inertia's client asks for it right
   after the page appears; the Rust handler runs a second time and answers with JSON.
4. `pages/Slow.tsx` renders `loaded ?? content`. React compares the two trees, so only the
   loading components are replaced.

Measured: first response 6 to 9 ms (the page at `/` takes about 1540 ms); loading
component visible after about 60 ms; a search shows the new list after about 30 ms.

Checked: a favorite chosen while loading stays on, the layout counter stays, the search
box keeps its node, focus and text through both steps, and the h1, card and button nodes
are the same before and after.

Problems found:

- **The slow parts are not in the first HTML.** Visitors without JavaScript see the
  loading component and never the content. This is the cost of the approach.
- **The fast part is rendered and sent twice**, once per request.
- **rust-rsc wraps every client component in a `<Suspense>` of its own.** A first attempt
  replaced those too and erased the search box and favorite buttons. The transform must
  tell a slow boundary from a client component wrapper; here it checks for async content.
- **Node ran React's development build in production** until `NODE_ENV=production` was set
  for the SSR process. Its output showed React's missing-key warnings while rendering `/slow`.

Not tested: data that changes between the two requests, an error in the slow part, a
visit that starts while the second request is still running, several slow parts arriving
at different times (they arrive together here), and back and forward buttons.

## Not tested

Forms and server actions, errors (a panic
in a component, an unregistered client component), back and forward buttons, partial
reloads, prefetching, more than one server-content prop per page, and navigation without
`preserveState` (the search box sets it; without it Inertia remounts the page).
