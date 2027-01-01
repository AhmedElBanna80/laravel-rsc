# Source of inertia-rsc

## Overview

React server components in Rust, in the pages of Inertia. A handler renders markup with `Rsc`, and gives the result to an Inertia page
as a prop. Slow parts follow later in the same response. The browser can call Rust functions, which are actions. Content and whole
pages can be cached.

The modules are private, except `testing` and some that only generated code uses. `lib.rs` exports the public names.
Three other parts must agree with this one: the [compiler](../../inertia-rsc-build/src/EGM.md), the
[macros](../../inertia-rsc-macros/src/EGM.md), and the npm package in `js/`.

- [rust_rsc](./rust_rsc/EGM.md) - node trees, and the writer of React's Flight format

### The way of a request

`install!` adds the middleware in this order. [lib.rs: `install`]

1. `FindCalls`, for all routes: turns the `POST` of an action into a `GET` of its page. [call.rs: `FindCalls`]
2. `StoredPages`, first in `web`: answers with a stored page, before a session starts. [stored.rs: `StoredPages`]
3. `CheckCalls`: refuses forged calls. [call.rs: `CheckCalls`]
4. `RscMiddleware`: runs the action, and sends slow parts after the page. [middleware.rs: `RscMiddleware`]
5. Inertia's own middleware, if `inertia = ...` is given.

## Interface

### Pages and content

- `Rsc` is an argument of a handler. `render` makes a `ServerContent`, which must be a top-level prop. `slot` and `instant` are
  its other methods. [render.rs: `Rsc`, `render`, `slot`, `instant`; content.rs: `ServerContent`]
- `Node` and `Props` are the tree. `RenderFailed` is the error of a component that failed. `style` makes the object of a `style` prop
  from CSS text. [lib.rs: `Node`, `Props`; render.rs: `RenderFailed`; style.rs: `style`]
- `text_stream` shows a stream of texts while it comes. `StreamedText` is for its items. The feature `ai` adds the events of Laravel's AI.
  [text_stream.rs: `text_stream`, `StreamedText`]
- `LongList` reads `?rows=` for a list that grows. `Heading` is a heading of an `.mdx` file. [long_list.rs: `LongList`; lib.rs: `Heading`]

### Actions

- `Action` is a function as a prop. `bind` fixes its next argument. [actions.rs: `Action`, `bind`]
- `ActionContext` has `extract`, `limit`, `flash`, `clear_history` and `skip_refresh`. [actions.rs: `extract`, `limit`, `flash`,
  `clear_history`, `skip_refresh`, `ActionContext`]
- `FormData` has `get`, `get_all`, `validate` and `check`. [actions.rs: `fn get`, `fn get_all`, `fn validate`, `fn check`, `FormData`]
- `FieldErrors` has the messages for a form, with `with` and `catch`. [actions.rs: `fn with`, `fn catch`, `FieldErrors`]
- `redirect` leaves an action or a component. [actions.rs: `redirect`]
- `Sealed` is a bound argument that the visitor can neither read nor change. [sealed.rs: `Sealed`]
- `is_action` tells middleware that a request is a call. [call.rs: `is_action`]

### Caches

- `cached`, `cache_tag`, `cache_life`, `CacheLife`, `update_tag` and `revalidate_tag` work with data. [cache.rs: `cache_tag`, `cache_life`,
  `CacheLife`, `update_tag`, `revalidate_tag`, `cached`]
- `CacheProps` is what an argument of a `#[use_cache]` function implements. [use_cache.rs: `CacheProps`]
- `connection`, `Connection`, `revalidate_path` and `store_pages` work with stored pages. [stored.rs: `connection`, `Connection`,
  `revalidate_path`, `store_pages`]
- `on_expire` tells a CDN what has changed. [cdn.rs: `on_expire`]
- `draft_mode` and `DraftMode` show an editor the site without anything stored. [draft.rs: `draft_mode`, `DraftMode`]

### The site

- `export_pages` and `export_pages_under` write the site as files. [export.rs: `export_pages`, `export_pages_under`]
- `Sitemap`, `SitemapUrl`, `SitemapIndex`, `RobotsTxt` and `WebManifest` are answers of a handler. [site.rs: `SitemapUrl`, `SitemapIndex`,
  `RobotsTxt`, `WebManifest`, `Sitemap`]
- Feature `images`: `Images` has the route `GET /_image`. `picture` reads a file in `public`, as `Picture`. [images.rs: `Picture`,
  `Images`, `picture`]
- Feature `og`: `ImageResponse` draws a node as a PNG. [og.rs: `ImageResponse`]

### Other

- `after` runs work after the response. `Consent` has the visitor's answers about cookies. `Tainted` holds a value that cannot be
  serialized. [after.rs: `after`; consent.rs: `Consent`; tainted.rs: `Tainted`]
- `on_request_error`, `RequestError` and `ErrorKind` are for a service that collects errors. [report.rs: `RequestError`, `ErrorKind`,
  `on_request_error`]
- `node_at` is for a Node process at another address. `CRAWLERS` has the words that tell a crawler.
  [node.rs: `node_at`; middleware.rs: `CRAWLERS`]
- From the macros crate: `action`, `once_per_request`, `page_query`, `stored_page`, `typescript`, `use_cache` and the derive `CacheProps`.
  [lib.rs: `action`, `once_per_request`, `page_query`, `stored_page`, `typescript`, `use_cache`, `CacheProps`, `inertia_rsc_macros`]
- Macros: `install!`, `rsx_mod!`, and for tests `check_typescript!` and `check_links!`. [lib.rs: `rsx_mod`, `check_typescript`, `install`,
  `check_links`]

### Tests of apps: `testing`

- `show` renders a node. Its `Shown` has `at_first`, `text`, `find`, `find_all`, `prop`, `assert_see` and `assert_dont_see`. [testing.rs:
  `fn at_first`, `pub fn text`, `pub fn find`, `pub fn find_all`, `pub fn prop`, `fn assert_see`, `fn assert_dont_see`, `show`, `Shown`]
- `action` and `submit` build a call, and `answer` reads its response as `Answer`. [testing.rs: `action`, `Answer`, `submit`, `answer`]
- `find` panics when nothing is found. Client components do not run: only their props and children are there.
  [testing.rs: `find`, `parts`]

### For generated code only

These are public but hidden. A change needs the same change in the compiler or the macros.

- For `.rsx` files: `child!`, `component!`, `later!`, `unchecked!`, `content!`, `Slot`, the `Via...` traits, `keyed`, `LinkTo`, `quick_markup`, `quick_list` and `Hole`.
  [lib.rs: `child`, `component`, `later`, `unchecked`, `content`, `Slot`, `ViaNode`, `keyed`; links.rs: `LinkTo`; quick_markup.rs: `quick_markup`, `quick_list`, `Hole`]
- `props` checks the props of client components by their type. `shapes` compares the objects of actions, and the names of an enum in a prop,
  while the app is compiled.
  [props.rs: `Accepts`, `MaybeAccepts`, `Takes`, `Gives`; shapes.rs: `Shape`, `Described`, `Declared`, `knows`]
- For `#[page_query]`: `PageQuery`, `empty_query`, `try_query`, `page_address`, `serde` and `Types::name`.
  [page_query.rs: `PageQuery`, `empty_query`, `try_query`, `page_address`; typescript.rs: `Types`, `name`]
- For the macros: `Registered`, `ActionFn`, `run_action`, `action_types`, `action_state`, `CacheCall`, `OnceCall`, `StoredHandler` and
  `run_stored_page`. [lib.rs: `Registered`, `ActionFn`, `run_action`, `action_types`, `action_state`, `CacheCall`, `OnceCall`,
  `StoredHandler`, `run_stored_page`]

## Invariants

### Rendering and slow parts

- Slow parts in a `<Suspense>` follow the page. `render` waits for everything, also for those, in three cases: a partial reload, a method other
  than `GET` and `HEAD`, and an async component or an open promise outside `<Suspense>`. Then a part that fails is the error of `render`.
  [render.rs: `render`, `find_slow`, `complete`; middleware.rs: `Kind`]
- A crawler gets the slow parts with the page. One in a `<Suspense>` that fails is a gap there. [render.rs: `render`; middleware.rs: `is_crawler`]
- `Kind::of` chooses by the method, and then by the headers, in a fixed order. `js/` sends these headers. [middleware.rs: `Kind`, `of`]
- On a first visit the rows are scripts before `</body>`. On a visit they are lines of JSON after the page.
  [stream.rs: `after_html`, `after_page`]
- Dropping `Rows` stops the work behind them. [stream.rs: `Rows`]
- The browser gets a digest for an error in a slow part, and the message only while Vite's dev server runs. The digest is
  `REDIRECT-...`, `HTTP-<status>-<id>` or an id. An error with a server status is in Laravel's log with that id; others are not. [render.rs: `render`, `RenderFailed`]
- Hooks hear only of errors with a server status. React's development output is used only while Vite's dev server runs.
  [report.rs: `tell`; render.rs: `render`]

### Node

- Whatever fails in Node, the page is sent, and the browser draws the slow parts from the rows. [node.rs: `html`]
- Node is asked at `http://127.0.0.1:13714`, if `node_at` gives no other. The address is one for the whole process. While Vite's dev server
  runs, that one is asked. When Node has several processes, slow parts go to the port of the one that has the page.
  [node.rs: `BASE`, `node_at`, `address`, `Place`]
- A request with slow parts has 20 seconds, and the health check 500 milliseconds. That Node is gone is reported once, and not for each
  page. [node.rs: `ask`, `is_there`, `has_gone`]

### Actions

- An action runs before the middleware of the page's route, and before `web` middleware that is added after `install!`. They do not guard
  it. [middleware.rs: `answer`]
- Anyone can call an action, with any arguments. Its id is `module::name`. An unknown id is 404, and wrong arguments are 422.
  [actions.rs: `run`, `id`, `refused`]
- Each call passes Laravel's check for forged requests, as a `POST`. Other middleware sees a `GET`. [call.rs: `CheckCalls`, `FindCalls`]
- Missing arguments are `null`, and more than needed are ignored. At most six. [actions.rs: `action_fn`, `argument`]
- Bound arguments are in the page, as JSON. Only `Sealed` hides them. It is for one argument of one action, and the action must still
  check what the visitor may do. [actions.rs: `row`; sealed.rs: `Sealed`, `in_place`]
- A whole number above 2^53 - 1 is refused, because a browser would round it. [actions.rs: `LARGEST`, `to_json`]
- Without scripts the answer to a call that worked is a 303. With them it is the result, and then the new page if there is one.
  [middleware.rs: `answer`, `see_other`; stream.rs: `with_page`]
- `redirect` is always an `Err`, to pass on. Two actions with the same module and name stop the app at the start.
  [actions.rs: `redirect`, `all_have_their_own_name`]

### Caches

- A result for everyone must hold nothing of one visitor. The CSRF token in it is an error. With the CSP nonce, or a text from `laravel::context`,
  it is not stored. Short texts and numbers are not noticed. [cache.rs: `refuse_secrets`, `of_the_request`]
- The key of `cached` is used as it is. Everything that the data depends on must be in it. [cache.rs: `cached`]
- The key of `#[use_cache]` has the program, the function, the arguments, the language and the address of the site. With `private` it also has the
  visitor, by a hash of the CSRF token. [use_cache.rs: `run`, `build`]
- Nodes in the arguments are not in the key. They are put back after the lookup. [use_cache.rs: `take`, `Passes`]
- Each tag has two stamps, and an entry keeps the ones from before it was made. Another `updated` stamp: make it first. Another
  `revalidated` stamp: show it, and make it again in the background. In something else that is being cached, it is made again first. [cache.rs: `Stamp`, `look`, `update_tag`, `revalidate_tag`]
- The stamps are always in the default store, also when the entry is in another one. [cache.rs: `look`]
- Work in the background has a lock. Without an entry there is none: visitors at the same time each make it. [cache.rs: `make_again`, `find_or_make_until`]
- What is made in something cached passes its tags on. Its time counts only if there is no `cache_life`. [cache.rs: `uses`, `make_and_keep`]
- Nothing is read or stored in draft mode. Errors are never stored. An error of the cache itself is the error of the call.
  [cache.rs: `find_or_make_until`, `make_and_keep`, `look`, `keep`]

### Stored pages

- Only for a `GET` of a `#[stored_page]` handler, without a query, in the usual spelling of the address. Not in draft mode, for a crawler, for an
  action, or when a header asks for the visitor's own page or a part of it. [stored.rs: `place`, `StoredPages`]
- While Vite's dev server runs, and for an export, the page is made each time. [stored.rs: `serve`]
- The page is made without the visitor: no cookies, no session, no IP address. `impersonal` is a list of the headers that stay, and not of those that
  go. Keep it so. [stored.rs: `impersonal`, `by_nobody`]
- Only a page with status 200 and without a failed part is stored. With SSR on, it also needs the HTML from Node. [stored.rs: `make`]
- `connection` marks a part as one of the visitor. The stored page has its fallback, and the browser asks for the visitor's own page.
  Outside a `<Suspense>`, and in any cached function, it panics. [stored.rs: `connection`, `part`]
- A CSP nonce is replaced by a random text in the store, and by a new nonce in each answer. [stored.rs: `into_response`]
- A CDN may keep a page only with `cdn`, if it is whole, at `APP_URL`, and has no nonce and no cookie. Its address must fit too: a
  document without `_rsc`, a visit with Inertia's version in `_rsc`. Else a CDN that ignores `Vary` could give JSON in place of a page.
  [stored.rs: `tell_the_cdn`, `is_for_the_site`, `has_its_own_address`, `serve`]

### Addresses

- The address that `page_address` writes is read back by Laravel's `Query` as the same value, except for spaces around a text, and a
  blank value or an empty list, which Laravel reads as the default. What is equal to the default is left out. [page_query.rs: `page_address`]
- Each route has at most one struct with `#[page_query]`, and the app has that route. Only `check_links!` looks at this, and
  not at structs in a module called `tests`. It fails
  in a test that sees neither a link nor a query of its own crate. [links.rs: `page_queries`, `check_links`; page_query.rs: `in_test`]
- `check_links!` tries the default of each query. Another value that cannot be in an address, such as an object, panics in `href`.
  [page_query.rs: `try_query`, `text`]

### Files from outside

- `<Image>` has fixed widths, and the qualities that the app sets. Anything else is 400. [images.rs: `WIDTHS`, `qualities`, `answer`]
- A picture of another site must be on the list of `allow`, and so must each address that it redirects to. [images.rs: `is_allowed`, `source`]
- `fetch` connects only to public addresses, and to the very ones that it has checked. It checks the list for redirects only, so the caller checks the
  first address. [files.rs: `fetch`, `public_addresses`, `is_public`]
- `ImageResponse` loads any public address, without a list. A `src` from a visitor could make it ask any public site. [og.rs: `load`]
- `public_file` refuses hidden files and `..`. It follows links in `public`. [files.rs: `public_file`]
- A source picture has at most 50 MiB, and sides of 16,384 pixels. A GIF or a moving WebP is passed on as it is, without a look at
  its sides. `picture` checks only the sides. [images.rs: `LARGEST_FILE`, `LARGEST_SIDE`]
- `export_pages` refuses a folder with files in it or in `public`, Vite's dev server (`public/hot`), and a page that needs the app.
  `export_pages_under` refuses an `ASSET_URL` that leads to another path of the same host. They write nothing until all
  pages are made and each address is known to be the name of a file, and of no folder.
  [export.rs: `export`, `needs_no_app`, `relative`, `file_and_folder`]

### Shared with the npm package

Headers, names in the address, formats and file names that the npm package knows too are changed on both sides in one commit. They are
in the table "Names shared with Rust" of [js/src/EGM.md](../../../js/src/EGM.md). A test looks on both sides for the names that it has
in backticks. When you find one that is missing there, add it.

## Side Effects

- **Cache**: entries have the prefix `inertia-rsc:use_cache:` or `inertia-rsc:page:`, and stamps `inertia-rsc:tag:`. Those of `cached` have
  the app's key. Locks are `inertia-rsc:cached:`, and the counts of `limit` are `inertia-rsc:action:`.
  [use_cache.rs: `run`; stored.rs: `place`; cache.rs: `stamp_key`, `make_again`; actions.rs: `limit`]
- **Session**: `flash` and `clear_history` of an action write Inertia's own keys. [actions.rs: `flash`, `clear_history`]
- **Disk**: pictures in `storage/framework/cache/images`, where the oldest files are removed. The folder of an export.
  [images.rs: `store`, `tidy`; export.rs: `export`]
- **Source files of the app**: in a local debug build, the first request writes `resources/js/server/*.ts`, and removes those of
  modules that have no actions any more. When the files are out of date, the test macros write them too, and then fail. With `CI` set they only fail. [middleware.rs: `handle`; typescript.rs: `write`, `apply_or_tell`; links.rs: `FILE`]
- **Log**: one warning for each page whose slow parts Node does not go on with, when a request for them fails or
  Node does not know the page. [node.rs: `lost`]
- **Network**: requests to Node, and to the sites of pictures. [node.rs: `ask`; files.rs: `fetch`]
- **Cookies**: `rsc_draft` is written and read, and `rsc_consent` is read. [draft.rs: `write`, `read`; consent.rs: `read`]
- **Whole process**: the address of Node, the crawlers, the hooks for errors and the hook for the CDN. They hold for all requests.
  [node.rs: `BASE`; middleware.rs: `OWN_CRAWLERS`; report.rs: `HOOKS`; cdn.rs: `CDN`]
- **Tasks**: late rows, work of `after`, and old data that is made again. [stream.rs: `produce`; after.rs: `after`; cache.rs: `find_or_make_until`]
- **Environment**: `INERTIA_RSC_BUILD` when the app is compiled, and `INERTIA_RSC_MARKUP` in a debug build. [lib.rs: `install`; quick_markup.rs: `FILE`]

## Verification

- Run: `cargo test -p inertia-rsc`
- With `images`, `og` and `ai`: `cargo test -p inertia-rsc --all-features`
- A change to what generated code calls: `cargo test --workspace`
