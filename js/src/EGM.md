# The npm Package `inertia-rsc`: Source

## Overview

This folder has three programs in one package:

- **In the browser and in Node**: it turns the server content that Rust writes into React elements, and extends Inertia
  for slow parts, actions, slots and pages fetched in advance.
- **In Vite**: the plugin finds the client components. In development it can also build and restart the Rust app.
- **On the command line**: `init`, `make page`, `upgrade`, `doctor`, `lsp`, `fmt` and `props`. They start in [props](props/EGM.md).

The Rust side is in `crates/inertia-rsc` and `crates/inertia-rsc-build`. Most files start with a comment that says what they are for. A source in brackets is `file:symbol`.

## Interface

### Public entry points

Only these are public. The names are the `exports` of `package.json`.

| Import | Exports |
| --- | --- |
| `inertia-rsc` [index.ts] | `mountWithServerContent`, `Rsc`, `Slot`, `forgetPages`, `ActionError`. Types: `RscProps`, `ServerContent`, `SlotProps`, `ErrorFallback`, `ErrorInfo` |
| `inertia-rsc/server` [server.tsx] | `renderPages`. Type: `RenderPagesOptions` |
| `inertia-rsc/vite` [vite.ts] | `inertiaRsc` (default). Type: `InertiaRscOptions` |
| `inertia-rsc/action` [action.ts] | `serverAction`, `ActionError`. Also `connect` and `inNode`, which are for this package itself |
| `inertia-rsc/error-boundary` [error-boundary.tsx] | `ErrorBoundary`, `catchError`, `Contain`. Types: `ErrorInfo`, `ErrorFallback`, `ErrorBoundaryProps` |
| `inertia-rsc/navigation` [navigation.ts] | `useRouter`, `usePathname`, `useSearchParams`, `useParams`, `useSelectedLayoutSegments`, `useSelectedLayoutSegment`, `useLinkStatus`, `useServerInsertedHTML`, `ReadonlyURLSearchParams`, `href`. Types: `Addresses`, `Address`, `NavigateOptions`, `AppRouter` |
| `inertia-rsc/link` [link.tsx] | `Link` (default), `useLinkStatus`. Type: `LinkProps` |
| `inertia-rsc/image` [image.tsx] | `Image` (default), `getImageProps`. Types: `ImageProps`, `ImageLoader` |
| `inertia-rsc/script` [script.tsx] | `Script` (default). Type: `ScriptProps` |
| `inertia-rsc/dynamic` [dynamic.tsx] | `dynamic` (default). Type: `DynamicOptions` |
| `inertia-rsc/offline` [offline.ts] | `useOffline`. Also `watchConnection`, `whenOnline` and `unlessLeaving`, which this package uses itself |
| `inertia-rsc/web-vitals` [web-vitals.ts] | `useReportWebVitals`. Type: `Metric` |
| `inertia-rsc/third-parties` [third-parties.tsx] | `useConsent`, `setConsent`, `GoogleAnalytics`, `sendGAEvent`, `GoogleTagManager`, `sendGTMEvent`, `GoogleMapsEmbed`, `YouTubeEmbed`. Types: `Purpose`, `Consent`, and the props of the four components |
| `inertia-rsc/playwright` [playwright.ts] | `instant`, `hydrated`, `streamed`, `barriers`. Type: `Barriers` |

`.rsx` files can also use `Link`, `Head`, `Form`, `Image`, `Script` and `Slot` without an import. A component of the app with
the same name goes first. [registry.ts:`builtIn`, `load`]

`inertia-rsc/playwright` is for the tests of an app: it imports nothing, and no other file here imports it. Its `hydrated` and `streamed`
read React's own notes on the page, so look at them when React is updated. [playwright.ts:`belongsToReact`, `isTakenOver`]

The options of the plugin are `clientDir`, `lazy`, `keepPages`, `offline`, `imageLoader`, `webVitalsAttribution`, `serve` and `scriptLimit`.
[vite.ts:`InertiaRscOptions`]

### Inside the package

| Task | Files |
| --- | --- |
| Start the app, and show content | `mount.tsx`, `rsc.tsx` |
| Decode content, and get its slow parts | `decoder.ts`, `registry.ts`, `rows.ts`. `flight.ts` and `flight-node.ts` import React's decoder, and only `decoder.ts` calls it |
| Render in Node | `server.tsx`, `server-inserted.ts` |
| Call actions | `actions.ts` (the browser), `action.ts` (what client components import), `arguments.ts` |
| Extend Inertia's requests | `http.ts` around `files.ts` (pages as files) and `cdn.ts` (addresses for a CDN) |
| Move between pages | `link.tsx`, `shells.ts` (fetched in advance), `slots.tsx` and `slot-state.ts` (a page in a page), `pages.tsx` (pages that keep their state), `long-list.ts`, `on-screen.ts`, `announcer.ts` |
| Find the components | `vite.ts`, [props/reader.ts](props/EGM.md). `clients.ts` and `image-loader.ts` are places that the plugin fills |
| Tell how large the scripts are | `script-sizes.ts`, for `vite.ts` |
| Build Rust in development | `rust.ts`, `quick-markup.ts` (shows changed markup before the build) |
| Show on the page what Rust does not check | `notices.ts`. `vite.ts` sends it |
| Serve editors | `lsp.ts`, `editor.ts`, `analyzer.ts` (rust-analyzer), `rust-view.ts`, `format.ts`, `messages.ts`, `process-group.ts` |
| Change or check an app | `init.ts`, `make.ts`, `upgrade.ts`, `doctor.ts` |

### Names shared with Rust

Change these on both sides, in one commit. Add what is missing: no other file has such a list. The Rust files are in `crates/inertia-rsc/src`, unless the crate is named.

| Name | Here | In Rust |
| --- | --- | --- |
| Format `2` in `$rsc`, and the fields of content | decoder.ts:`FORMAT`, `ServerContent` | render.rs:`FORMAT`, content.rs:`ServerContent` |
| `X-Rsc-Stream`, `X-Rsc-Build`: slow parts asked for. The answer is `ndjson` | rows.ts:`requestRows` | middleware.rs:`x-rsc-stream`, stream.rs:`x-rsc-build`, `lines_follow` |
| `X-Rsc-Visit`, `X-Rsc-Content`: a page with its slow parts in one answer | http.ts:`visit` | middleware.rs:`x-rsc-visit`, stream.rs:`x-rsc-content` |
| `X-Rsc-Slot`, `X-Rsc-Shell`, `X-Rsc-Own`, `X-Rsc-Stored` | slots.tsx:`openIn`, shells.ts:`load`, `OWN`, cdn.ts:`throughCdn` | middleware.rs:`x-rsc-slot`, `x-rsc-shell`, stored.rs:`OWN`, `STORED_HEADER` |
| `X-Rsc-Action`, `_rsc_action`, `_rsc_args`, `$args`, `$form` | actions.ts:`run`, `bodyOf`, action.ts:`formFields`, arguments.ts:`query`, `ARGS` | call.rs:`x-rsc-action`, `ACTION`, `ARGS`, `ARGS_FIELD`, actions.rs:`MARK` |
| An action in the content: its id, a space, and the bound arguments as JSON | registry.ts:`parseId` | actions.rs:`row` |
| The first line of an answer to an action, which has `X-Rsc-Action` too, with `result`, `redirect`, `state`, `page` and `content` | actions.ts:`run` | stream.rs:`ACTION`, `answer`, `with_page`, middleware.rs:`answer` |
| `markup.json`, in the folder `rsx` | quick-markup.ts:`readTemplates` | inertia-rsc-build/src/lib.rs:`markup.json` |
| `__rsc`, the rows in the document | rows.ts:`followDocument` | stream.rs:`after_html` |
| `<!--rsc-html:…-->`, `done`, `gone`, and the message in `$rsc` | server.tsx:`renderPages`, `DONE`, `GONE`, `Message` | node.rs:`STORED`, `take_mark`, `DONE`, `GONE`, `ask` |
| The id of the content as the `nonce` of a script, until Rust puts the real one there. The text must be the same to the letter, or a content security policy stops the scripts | server-inserted.ts:`NoncePlace`, server.tsx:`nonce` | middleware.rs:`place_of_nonce`, `with_nonce`, stream.rs:`nonce_attribute` |
| `Script` with `beforeInteractive`, which needs that nonce | script.tsx:`Script` | render.rs:`beforeInteractive` |
| Node waits 10 seconds, and Rust 20 for Node. Rust must wait longer | server.tsx:`WAIT` | node.rs:`ask` |
| Node keeps an idle connection for 95 seconds, and Rust for 90, which is the default of reqwest. Node must keep it longer | server.tsx:`IDLE` | node.rs:`ask` |
| Digests `REDIRECT-…`, where the address follows, and `HTTP-…`, where the status follows | error-boundary.tsx:`REDIRECT`, `statusOf`, mount.tsx:`onRecoverableError` | render.rs:`REDIRECT`, `HTTP` |
| `_rsc` in the address, for a CDN | cdn.ts:`addressed` | call.rs:`VISIT` |
| `rows` in the address | long-list.ts:`ROWS` | long_list.rs:`NAME` |
| The files of an exported site: `films/1.json` for the page /films/1, and `index` for the first page | files.ts:`fileFor` | export.rs:`file_of` |
| `inertia-rsc-files`, the mark in an exported `404.html` | mount.tsx:`inertia-rsc-files` | export.rs:`knows_files` |
| `/_image`, and the allowed widths | image.tsx:`optimized`, `SMALL`, `DEVICES` | images.rs:`PATH`, `WIDTHS` |
| Cookie `rsc_consent` | third-parties.tsx:`COOKIE` | consent.rs:`NAME` |
| `INERTIA_RSC_MARKUP`, a file with the changed templates by module and number. The app looks again after 10 ms, and Vite must wait longer before it tells the browser | rust.ts:`serveRust`, quick-markup.ts:`give`, `SEEN` | quick_markup.rs:`FILE`, `Templates`, `LOOK_AGAIN` |
| What the generated TypeScript imports and extends | action.ts:`serverAction`, navigation.ts:`Addresses` | typescript.rs:`HEAD`, links.rs:`declaration` |
| The address of a page with a query: blank values are left out, and the name of a list ends in `[]`. Its types are in `queries`, by route | navigation.ts:`href`, `Queries` | page_query.rs:`page_address`, links.rs:`declaration` |
| `app-routes.d.ts`, in the folder `server` | props/reader.ts:`ADDRESSES` | links.rs:`FILE`, typescript.rs:`FOLDER` |
| `client-props.json`: its format `1`, and the hash of a file, which is FNV-1a without the `\r` of a line end | props/reader.ts:`FORMAT`, `Shape`, `describe`, `hash` | inertia-rsc-build/src/manifest.rs:`FORMAT`, `parse`, `file_hash`, inertia-rsc-build/src/lib.rs:`client_components` |
| Compiled files in `rsx`, and a syntax error as path:line:column: message | editor.ts:`COMPILED`, `problems`, rust.ts:`firstError` | inertia-rsc-build/src/lib.rs:`run_to`, `Error` |
| Which files are client components | props/reader.ts:`componentName`, `isClientFile` | inertia-rsc-build/src/lib.rs:`is_component`, `files` |
| `resources/js/components`, their folder when none is given | vite.ts:`inertiaRsc`, init.ts:`CLIENT_DIR`, props/cli.ts:`resources/js/components` | inertia-rsc-build/src/lib.rs:`run_to` |
| Built-in components, and the props of each | registry.ts:`builtIn`, link.tsx:`LinkProps`, image.tsx:`ImageProps`, script.tsx:`ScriptProps`, slots.tsx:`SlotProps`, form.tsx:`Form`, head.tsx:`Head` | inertia-rsc-build/src/manifest.rs:`BUILT_IN` |
| What is a tag | rust-view.ts:`isTag` | inertia-rsc-build/src/parse.rs:`jsx_ahead` |

`X-Rsc-Answer` is never sent: it marks a visit that `http.ts` answers itself. [http.ts:`ANSWER`]

## Invariants

**Exported sites**

- On the page for what is not there, `mount.tsx` takes the address from the browser, since the page was made at `/404`.
  [mount.tsx:`mount`]

**Loading order**

- `decoder.ts` imports `registry.ts` first. That sets the webpack globals which React's decoder reads when it loads.
  [decoder.ts:`read`; registry.ts:`globals`]
- Client components import some files directly, maybe before the package is ready. So `action.ts`, `error-boundary.tsx`,
  `navigation.ts`, `dynamic.tsx`, `offline.ts` and `link-status.ts` may import only files that do not load the rest.
  `navigation.ts` imports `shells.ts` when it is needed. [navigation.ts:`appRouter`]
- Code for the browser uses nothing that the oldest browsers of the README lack: `js/test/browsers.test.mjs` looks up each name. Ask first
  whether a newer one is there, and name it in `ASKS_FIRST` of that test. [announcer.ts:`isVisible`; script.tsx:`requestIdleCallback`]
- The names `./clients.js`, `./image-loader.js` and `./flight.js` are what the plugin replaces. Keep them, and keep the
  exports of `clients.ts` the same as what `clientsModule` and `load` write. [vite.ts:`resolveId`, `load`, `clientsModule`]

**Content**

- Content that is refused is a rejected promise, which `Rsc` shows as a failure. It is refused for another format, no plugin,
  the other build of React, or other client components. For the last reason the browser loads the page again, once for each pair of builds, in production.
  [decoder.ts:`refusal`, `loadAgain`]
- Trees are kept by object, never by text: requests in Node must not share them. [decoder.ts:`decoded`]
- Node cannot wait for a decode. `renderPages` decodes the top-level props first, and `Rsc` throws for any other.
  [server.tsx:`renderPages`; rsc.tsx:`Content`]
- Who calls `requestTree` must call its `leave`. Without users the request is stopped. [decoder.ts:`requestTree`, `use`]
- A `null` row ends a content. Content that has not ended when the answer ends has failed. Stopping a request is no failure.
  [rows.ts:`Rows`, `addLines`]
- A refresh of the same page is shown only when all of it is there, so a failure changes nothing. [rsc.tsx:`Shown`]

**Visits and actions**

- `mount` registers its `navigate` listener before `actions.ts` does, so `open` is right when that one runs. [mount.tsx:`mount`]
- Actions run one at a time, in order. Their arguments are read at the call. The next one does not wait for slow parts.
  [actions.ts:`callServer`]
- After a change, `forgetShells` and `forgetPages` remove what was kept: after any visit that is not GET, and after an action
  that redirects. An action that brings a new page calls only `forgetShells`. [mount.tsx:`mount`; actions.ts:`run`, `follow`]
- Arguments that JSON would change without a word are errors. Two are not: a `Date` becomes its ISO text, and `undefined` becomes `null`, or is
  left out as a field. [arguments.ts:`encode`]
- An action sends the cookie `XSRF-TOKEN` as `X-XSRF-TOKEN`, and `X-Inertia-Version` and `X-Socket-Id` when they are known.
  [actions.ts:`run`]
- With `offline`, an action without an answer is sent again when the connection is back. So it can run twice. [offline.ts:`whenOnline`]
- A redirect of an action or a component goes only to `http` and `https`. [actions.ts:`follow`; error-boundary.tsx:`Go`]
- If the app gave Inertia a client of its own, that one still sends visits, shells and slots. `visit` is only for Inertia's own client.
  Slow parts and actions always use `fetch`. [http.ts:`extendClient`; rows.ts:`requestRows`; actions.ts:`run`]
- What is open in a slot is the prop `content@modal`, and `$slot` says what is behind it. The last `@` counts.
  [slot-state.ts:`slotOf`, `nameOf`, `Opened`]
- `keepPages` uses internals of React and Inertia. If they change, it warns and keeps no page. [pages.tsx:`pageContext`]

**Node**

- The time limits work together: `START` is below the five seconds of Inertia's gateway. Rust allows twice `WAIT`.
  [server.tsx:`START`, `WAIT`, `FINISH`, `ABANDONED`]
- State that must outlive a reload by Vite's dev server is on `globalThis`. [server.tsx:`shared`]

**Consent**

- Nothing is asked of Google before the answer for its purpose is `true`, unless `consent={false}`. The visitor can also
  ask for one frame alone. [third-parties.tsx:`useMay`, `Frame`]

**Vite**

- The Node build is named `app.js` if the app gives no name, because Laravel looks for that one. There is one copy of React, and the decoder
  is in the Node build. [vite.ts:`config`]
- Files are watched by polling when `CHOKIDAR_USEPOLLING` is set, and not `0` or `false`. [vite.ts:`config`]

- After a build for the browser, the plugin tells the compressed size of each entry file with all that it imports, and what each thing that
  is fetched later adds. What two of these share counts for both. When the entry file with one of them is over `scriptLimit`, in kB of 1000
  bytes, the build fails before it writes a file. [vite.ts:`generateBundle`; script-sizes.ts:`sizesOf`, `overLimit`, `inWords`]

**Tools**

- `init` and `makePage` check first and write last. What `init` does not recognize, it leaves to the developer, in `left`. A
  second `init` changes nothing. [init.ts:`init`, `Outcome`; make.ts:`makePage`]
- `upgrade` brings an app to the version of this package, so it must come from the new one. It changes only versions, and stops before the first change
  when it cannot go on. A change of the library that can stop an app needs an entry in `CHANGES`. [upgrade.ts:`upgrade`, `uncommitted`, `CHANGES`]
- `doctor` only reads. Its versions come from `package.json` and `LARAVEL`. [doctor.ts:`examine`; init.ts:`LARAVEL`]
- `format` reads its result again and compares. If the meaning would change, it throws `FormatError`. [format.ts:`format`]
- `rustView` keeps every position, and accepts markup that is not finished. [rust-view.ts:`rustView`]
- `serve` of the plugin must start with `cargo run`. Only the newest good build starts the app, and the old app stops first.
  [rust.ts:`buildCommand`, `serveRust`]
- Only the module that Vite's dev server makes for the browser imports `notices.ts`, so a build has nothing of it. Each page asks for the
  notices when it opens, and gets the new ones after a change. [vite.ts:`NOTICES_MODULE`; notices.ts:`NOTICES`, `showNotices`]

## Side Effects

**In the browser**

- Requests to the app: visits, slow parts, actions, shells, and `/favicon.ico` to look for the connection if `offline` is on.
  [http.ts:`visit`; rows.ts:`requestRows`; actions.ts:`run`; shells.ts:`load`; offline.ts:`isReachable`]
- Requests to Google after consent: `www.googletagmanager.com` or `gtmScriptUrl`, `www.google.com` for maps, and
  `www.youtube-nocookie.com`. [third-parties.tsx:`GoogleTagManager`, `GoogleMapsEmbed`, `YouTubeEmbed`]
- It replaces Inertia's HTTP client for the whole page. [http.ts:`extendClient`]
- It can load the document again or leave it: for new scripts, a new version of the app, or another site.
  [decoder.ts:`loadAgain`; rows.ts:`requestRows`; actions.ts:`leaveFor`; files.ts:`throughFiles`]
- Storage: `inertia-rsc:loaded-again` in `sessionStorage`, `inertia-rsc:consent` in `localStorage`, and the cookie
  `rsc_consent` for a year. [decoder.ts:`loadAgain`; third-parties.tsx:`KEY`, `writeCookie`]
- Globals: `__webpack_require__`, `__webpack_chunk_load__`, `__rsc`, the layers of Google, and `ga-disable-…`.
  [registry.ts:`globals`; rows.ts:`followDocument`; third-parties.tsx:`layers`]
- It adds `<rsc-announcer>` to the body, and the scripts of `<Script>`. While you develop, also a box with TypeScript's errors, and it writes
  them to the console. [announcer.ts:`start`; script.tsx:`load`; notices.ts:`showNotices`]

**In Node, for pages**

- `renderPages` makes each HTTP server of its process, also Vite's while you develop, keep idle connections for 95 seconds at least, from
  the server's first request on. It leaves longer times, and 0, which is for ever. Rust keeps them for 90, and what it sends while Node closes one is lost. [server.tsx:`stayConnected`, `IDLE`]
- `renderPages` keeps unfinished pages in memory until Rust has fetched them, or a time limit ends. [server.tsx:`Rendering`]
- With Inertia's `cluster: true`, a process that crashed is started again, if one has ever listened. After 10 in a row that stop
  before they listen, the last of these is not replaced, and Node ends with code 1 when no process is left. One that had
  listened is still replaced. A process with an unfinished page listens on a
  free port of `127.0.0.1`. [server.tsx:`startAgain`, `ownPort`]

**On the developer's computer**

- The plugin writes `client-props.json` beside `clientDir`. [vite.ts:`inertiaRsc`]
- With `serve`, it runs Cargo and the app, and ends both when Vite ends. [rust.ts:`serveRust`]
- `quick-markup.ts` runs the app's compiled `build.rs`, and has a temporary folder. After two runs that were too slow or made something
  else, it leaves that `build.rs` alone. Too slow is more than a second; the tests set another limit. [quick-markup.ts:`QuickMarkup`, `TRIES`, `TOO_LONG`, `tooLong`]
- The language server builds the app with Cargo, and starts `rust-analyzer` and `rustfmt`.
  [lsp.ts:`Check`, `serve`; analyzer.ts:`Analyzer`; format.ts:`rustfmt`]
- `init`, `makePage` and `upgrade` write files of the app, and `upgrade` asks git about them. [init.ts:`init`; make.ts:`makePage`; upgrade.ts:`upgrade`]

## Verification

- Run: `npm test` at the root of the repository. It compiles this folder to `js/dist`, and the tests in `js/test` read that.
  [package.json:`test`]
- Those tests open no browser. `scripts/test.sh` runs the browser checks. See [scripts](../../scripts/EGM.md).
