# Versions

The aim: a developer who knows Next.js can use server components and server actions in
a Laravel Rust app with Inertia, with little to relearn. The design is in
[designs/inertia-rsc.md](designs/inertia-rsc.md), and what comes next in [SPRINTS.md](SPRINTS.md).

Each version is usable on its own, ends with its tests passing in production and
development mode, and is reviewed independently before it is merged. The milestone numbers are those of
the design.

| Version | What a developer gets | Next.js counterpart | Evidence so far |
|---|---|---|---|
| **0.1** (milestones 1, 2) | `.rsx` server components on Inertia pages, client components inside them, hydration, navigation answered by Rust alone, failures on Laravel's error pages | Server and client components | **Built** |
| **0.2** (3) | `<Suspense>` streams: fallback at once, each part when it is ready. Inline scripts carry Laravel's CSP nonce | Streaming, `loading` states | **Built** |
| **0.3** (6) | Server actions: `<form action>`, `bind`, `useActionState`, `useFormStatus`, redirects, refresh after an action; the signed-in user and Laravel validation inside an action | Server Actions | **Built** |
| **0.4** (4) | The Vite plugin: a file in the components folder is a client component, nothing to register. Mismatched builds are detected | `'use client'` without registration | **Built** |
| **0.5** (5) | Props checked for type and serialization against the `.tsx` file; Rust structs passed as they are; action arguments checked too | TypeScript across the boundary | **Built** |
| **0.6** (7) | Clear errors: misspelled components, `<title>` in `.rsx`, a failing slow part; `<Deferred>` | `error` boundaries, dev overlay | **Built** |
| **0.7** (new) | Actions in one request; forms that work without JavaScript; file uploads | The same | **Built** |
| **0.8** (new) | Streamed parts as HTML, visible before the scripts have loaded; everything in place for search engines; navigation in one request | The same | **Built** |
| **0.9** (new) | A link component with prefetching, subfolders for `.rsx` and components, spread attributes; measurements against a plain Inertia page; documentation; interfaces frozen | `next/link`, file layout | **Built** |
| **1.0** (8) | rust-rsc copied in, both packages published to crates.io and npm, a fresh app installs and streams | | **Built**, except for publishing itself: [publishing.md](publishing.md) |
| **1.1** (new) | Cached data with tags, which an action can expire; a movie app that uses it | `'use cache'` for data, `cacheTag`, `updateTag`, `revalidateTag` | **Built** |
| **1.2** (new) | Cached components and functions: the arguments are the key, `children` pass through, tags inside; laravel-rust 0.6.0 | `'use cache'` on components and functions, `cacheTag`, `cacheLife` | **Built** |
| **1.3** (new) | Data read once for each request; promises as props of client components; request data in a cached function is refused or not stored | `cache` from React, `use(promise)`, the error for `cookies()` in `'use cache'` | **Built** |
| **1.4** (new) | Pages that appear at once and stay as they were; titles, raw HTML and a search form in `.rsx`; work after the response; the Rust app built again by Vite | Prefetched shells, `<Activity>`, `generateMetadata`, `next/form`, `after`, Fast Refresh | **Built** |
| **1.5** (new) | Hooks for navigation, a page that opens over a page, scripts, components loaded later, the status of an error in a page that was already sent, work without a connection | `next/navigation`, parallel and intercepting routes, `next/script`, `next/dynamic`, `catchError`, `useOffline` | **Built** |
| **1.6** (new) | Pictures of the right size, pictures from markup, Markdown with components, files for search engines | `next/image`, `ImageResponse`, MDX, `sitemap`, `robots`, `manifest` | **Built** |
| **1.7** (new) | Pages that are made once, with room for the visitor; draft mode; caches for one visitor or in another store; encrypted arguments of actions; a hook for errors; values that cannot be sent | Static pages, partial prerendering, `connection`, `draftMode`, `'use cache: private'`, `onRequestError`, `taint` | **Built** |
| **1.8** (new) | Visits read out to screen readers; stored pages for a CDN; a warning and a test helper for pages that are not instant; a service of the app for pictures; the app's own list of crawlers; styles of CSS-in-JS in the first HTML; the cause of a measurement; an audit that a script checks | Route announcer, `s-maxage`, `instant`, `loader`, `htmlLimitedBots`, `useServerInsertedHTML`, `webVitalsAttribution` | **Built** |
| **1.9** (new) | Laravel Rust 0.7; `npx inertia-rsc init`; tested in Laravel's own starter app; `npx inertia-rsc doctor`; a security review; the tests on Linux | Installing and starting an app | **Built** |
| **1.10** (new) | `npx inertia-rsc make page`; the times of async components in the browser's Performance panel; measured against Next.js on Node and on Bun; Node uses a third of the memory under load | `create-next-app` and its page, request insights | **Built** |
| **1.11** (new) | Tested in the engines of Safari and Firefox; `on_expire` tells a CDN what has changed; `#[stored_page(static)]`; `cx.limit(…)` in an action; objects of an action compared field by field with the component's type | `dynamic = 'error'`, and checks that TypeScript does in Next.js | **Built** |
| **1.12** (new) | A VS Code extension and a language server for `.rsx` files: colours, closing tags, errors at their place, props while typing, a jump to a component; in development a note when Safari would show a page late | The TypeScript plugin of Next.js | **Built** |
| **1.13** (new) | `inertia-rsc fmt`; suggestions, types and jumps for the Rust in `.rsx` files, through rust-analyzer; a test that follows the README in a new app; the browser checks notice what flickers | Prettier and the editor support that JSX has | **Built** |
| **1.14** (new) | `testing::show` runs a page in a normal Rust test, with its slow parts; Google Analytics, Tag Manager, maps and videos that wait for the visitor's consent; server content takes 40% less time to make and to write | `@next/third-parties` | **Built** |
| **1.15** (new) | Rust knows what a visitor has agreed to; `testing::action` and `submit` call an action in a normal Rust test; `check_links!` finds links that lead to no page, and gives TypeScript the app's addresses; settings for Neovim and Helix | `typedRoutes` | **Built** |
| **1.16** (new) | Several Node processes for the first HTML, each reachable for its own slow parts; a lost connection is noticed also when it went before the scripts ran; `//!` at the top of an `.rsx` file; the documentation as a site | several processes behind one address | **Built** |
| **1.17** (new) | A crashed Node process is started again, and `on_request_error` hears when Node is gone; ids, a list of headings, checked links and coloured code in Markdown; errors name the component, its line in the `.rsx` file and what is around it | component stacks, `@next/mdx` with its plugins | **Built** |
| **1.18** (new) | An example with accounts, teams and permissions, and what it needed: sign-in errors as messages, the page that was asked for, flash messages, sessions that have ended; lists that grow while the visitor scrolls; a guide for coding agents, which `init` adds | the authentication guide, `AGENTS.md` of `create-next-app` | **Built** |
| **1.19** (new) | Pages that follow changes: server content as a live prop; an action that redirects ends when the next page is on screen or has failed, and the browser loads one that cannot be fetched; going back never shows for a moment what was left; the tests on GitHub, and releases as files (not tried yet) | loading the document when a page cannot be fetched | **Built** |
| **1.20** (new) | What is open in a `<Slot>` follows changes, and closes when it is gone; what follows changes is new after going back; Node at another address (not tried with another computer yet); a form in a layout keeps its state when the visitor turns out to be signed out; the team app invites people by email; an extension for Zed (not seen on screen yet) | | **Built** |
| **1.21** (new) | The answer of a language model is shown while it is written, and closing the tab stops it, as does leaving after a visit; pages that are the same for everyone can be written as files, for a host without a server | nested `<Suspense>` over the stream of a model; `output: 'export'` | **Built** |
| **1.22** | While you develop, a changed text is on screen at once, and other changes after the build; pages as files work at a path of their host, not tried with a real one; eighteen checks must fail in a weekly job without the code they guard; Node keeps idle connections longer than Rust does | Fast Refresh; `basePath` with `output: 'export'` | **Built** |
| **1.23** | A guide and a tested container file for a server, not tried on a real one; a script that loads pages thousands of times and fails when one lacks a part or memory grows; while you develop, a new tag without Rust code is on screen before the build; filters and page numbers in an address have one type, for the page and its links | `searchParams`, and `typedRoutes` also for the query; self-hosting; Fast Refresh | **Built** |
| **1.24** | The browser checks also run each week in Chromium 112, and two examples in Firefox 113, and look for what keeps people from using a page; an enum goes to a client component as it is; a build tells how large the scripts are, and can have a limit; a component with a TypeScript error no longer stops the Rust build | The browsers that Next.js supports; the sizes in `next build` | **Built** |
| **1.25** (new) | While you develop, a TypeScript error in a client component is on the page; the compiler warns about markup that keeps people from using a page; helpers for an app's own browser tests; `npx inertia-rsc upgrade` brings an app to a new version | The error overlay; the rules for accessibility in `eslint-config-next`; `next upgrade` | **Built** |

0.1 to 0.3 give the core of the Next.js model. 0.4 to 0.6 make it safe to work with.
0.7 to 0.9 close the known differences from Next.js.

## Changes to the approved design

- **Server actions come before the Vite plugin and the prop check**, because they are
  part of the goal and already prototyped.
- **0.7, 0.8 and 0.9 are new.** The design lists their contents as deferred.
- **Milestone 0 is spread out.** Each untested item is tried in the version that needs it.
- **1.0 is ready to publish, and the author publishes it.** The design waits for an app outside
  this repository to use the library first (decision 12). Whether that condition still holds
  is open.
- **A page title is set with `<Head>`**, not with `<title>` alone: Inertia manages the title
  and removes the one React adds. Since 1.4 it can be in an `.rsx` file.

- **Streaming (0.2) differs from the design in five ways.** The app's script moves to the
  end of the page, so no marker script is needed. Content carries the `url` it answers.
  Parts that are ready at once are part of the first piece. Reloading the same page keeps
  what is on screen, also outside server actions. After a navigation, slow parts are
  matched by prop name, because Inertia prepares props at the same time.
- **Actions (0.3) differ from the design in four ways.** `#[action]` marks a function and
  one `route_actions(route)` finds them all, so there is no list to keep. Rust is the
  source of the types: `resources/js/server/` is generated from it, one file for each
  Rust module, with functions to import. A form arrives as
  `FormData`, validated on request, not as a typed argument. All slow parts are awaited
  before the call ends, so a form stays pending until the page is up to date; only a
  redirect to another page does not wait for them.
- **The build id (0.4) differs from the design in two ways.** It covers the names of the
  client components, and their props from 0.5 on; the format of the content is checked
  separately. While you develop it is not compared, because Vite sees a new component
  before Rust is compiled again. A component that is missing is then named in the error.

- **Props (0.5) differ from the design in three ways.** A component with a TypeScript error
  is a warning in the Rust build, not a stop: it may import an action whose TypeScript file
  Rust writes only once it compiles. `vite build` and `props --check` do stop. A function
  prop accepts a Rust action, with its arguments and answer compared for texts, numbers,
  booleans, lists and forms. A text from a variable is checked against `'a' | 'b'` in debug
  builds.
- **Errors (0.6) differ from the design in four ways.** The app contains a failing part with
  `ErrorBoundary`, imported from `inertia-rsc/error-boundary`. Names of client components
  shorter than six letters allow one mistake, not two, and swapped letters are one mistake.
  A misspelled `<Suspense>` is found as well. The checks are in one file, `errors.mjs`.
- **Actions in one request (0.7).** A call is posted to the address of the page, so
  `route_actions` is gone, and `install!(middleware)` takes the place of `middleware!()`.
  The answer has the result, the page as Inertia makes it, and its slow parts. Inertia gets
  that page through the HTTP client that an app may supply, so Inertia is unchanged.
  Two points were settled. The page is refreshed after each action, unless the action
  calls `cx.skip_refresh()`. The page's own middleware runs after the action: running it
  before would not protect the action, because the caller chooses the page.
- **Streamed HTML (0.8).** Inertia's Node process is extended, not replaced: the page is
  rendered through Inertia's own gateway, and Rust then exchanges rows for HTML with the
  same address. When Node cannot go on, the browser draws the slow parts as before.
  Without JavaScript a person still sees the fallbacks, as in Next.js.
- **Links, folders and spread (0.9).** `<Link>` is built in, where the design leaves it to
  the app. It fetches a page in advance on hover and only when asked, as Inertia does.
  `{...values}` can be anywhere on an HTML element since 1.0. On a server component it
  comes first, because Rust's own `..values` works that way.
- **The copy of rust-rsc (1.0)** is in `crates/inertia-rsc/src/rust_rsc`, not in `vendor`, so
  that it is part of the crate. It has only what is used, without the HTML renderer. The
  original stays a test dependency of the example, to compare the output with.

- **Stored pages (1.7) are made as for a guest**, by the first middleware of the `web` routes, before a session
  starts. The part of a visitor comes with a second request, and not in the same answer as in Next.js: that answer can then
  set cookies, carries the visitor's shared props, and the stored one has nothing of anyone.

- **A CDN (1.8) gets a stored page only when the handler asks for it.** Next.js sends `s-maxage` for every static page.
  Here an action that calls `update_tag` seems to change nothing when a CDN still has the old page, so the developer chooses.
  Since 1.11 the app can tell its CDN, with `on_expire`.
- **The warning about a page that waits (1.8) measures it.** Next.js finds it in the code. Rust cannot see whether a slow
  component only reads what is cached, so a short wait is not reported.

## Not planned

Next.js's file conventions (`layout.tsx`, `loading.tsx`, `error.tsx`): pages stay
Inertia pages, and routes stay Laravel's.
