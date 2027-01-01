# The interface

What an app may rely on. From 1.0 on, a change that breaks any of this needs a new major
version. Everything else can change at any time, also when Rust or TypeScript lets you
reach it.

**`inertia-rsc`**

- `#[once_per_request]`, since 1.3. `after`, since 1.4
- `Rsc` as a handler argument, `Rsc::render`, `ServerContent`, `RenderFailed` and its `id`
- `rsx_mod!`, `install!` with `inertia` and `forgery`, `check_typescript!`, `is_action`
- `Node` as a type, and `Props::new`, `with` and `with_all`
- `#[action]`, `Action` as the type of a prop and its `bind`, `#[typescript]`,
  `ActionContext`, `FormData`, `FieldErrors`, `redirect`
- since 1.5: `Rsc::slot`
- since 1.14: `testing::show` and `Shown`; since 1.15 `testing::action`, `submit` and `answer`, `Consent`, and `check_links!`
- since 1.6: `Sitemap`, `SitemapUrl`, `SitemapIndex`, `RobotsTxt`, `WebManifest`, `style`; with the feature `images` also
  `Images`, `picture` and `Picture`; with the feature `og` also `ImageResponse`. How a picture looks to the last pixel is not covered
- since 1.7: `#[stored_page]` with `paths`, `store_pages`, `connection` and `Connection`, `revalidate_path`, `draft_mode` and
  `DraftMode`, `Sealed`, `Tainted`, `on_request_error`, `RequestError` and `ErrorKind`; `private` and `store` of `#[use_cache]`, and
  `CacheLife::profile`
- since 1.8: `cdn` of `#[stored_page]`, `crawlers` of `install!` and `CRAWLERS`, whose words can change, and `Rsc::instant`
- since 1.9: the commands `npx inertia-rsc init` and `npx inertia-rsc doctor`, and since 1.10 `npx inertia-rsc make page`, but not the words they print
- since 1.11: `static` of `#[stored_page]`, `on_expire`, and `limit` of `ActionContext`
- since 1.18: `LongList`, `FieldErrors::catch`, `flash` and `clear_history` of `ActionContext`, and a Laravel `Redirect` in `redirect`.
  Not the words of the messages
- since 1.19: server content in `inertia::live(…)`, and the header `X-Socket-Id` that an action sends
- since 1.20: `node_at`
- since 1.21: `text_stream` and `StreamedText`, with the feature `ai` also for the events of Laravel's AI; `export_pages`, but not what is
  in its `.json` files
- since 1.22: `export_pages_under`
- since 1.23: `#[page_query]`, its `href` and its `Default`
- since 1.24: an enum without data and with `#[typescript]` as the prop of a client component, and `Clone` of `Action`
- `cached`, `update_tag` and `revalidate_tag`, since 1.1. `#[use_cache]`, `cache_tag`,
  `cache_life`, `CacheLife` and `#[derive(CacheProps)]`, since 1.2. How they are stored is not covered:
  after an update, cached data may be made again

**`inertia-rsc-build`**

- `mdx_components`, since 1.6. `mdx_heading_ids`, `mdx_highlight`, `mdx_links` and `HEADINGS`, since 1.17, but not which words get
  which colour
- `Compiler::new`, `client_dir`, `run`, `run_or_exit`, and the default folder

**The npm package**

- `inertia-rsc`: `mountWithServerContent`, `Rsc` and their types, and `forgetPages` since 1.4. What is in a
  `ServerContent` is not covered
- `inertia-rsc/action`: `ActionError`, for client components. The main entry has it too
- `inertia-rsc/server`: `renderPages`
- `inertia-rsc/vite`: the plugin, with `clientDir` and `lazy`, and since 1.4 `keepPages` and `serve`
- `inertia-rsc/error-boundary`: `ErrorBoundary`, whose fallback gets `error` and `retry`
- since 1.5: `inertia-rsc/navigation`, `/link`, `/dynamic`, `/script`, `/web-vitals` and `/offline`, `catchError` in
  `/error-boundary`, and `offline` of the plugin. Since 1.6: `inertia-rsc/image`
- since 1.8: `inertia-rsc/playwright`, `useServerInsertedHTML`, `loader` of `<Image>`, and `imageLoader` and
  `webVitalsAttribution` of the plugin. The texts of warnings are not covered, nor what gets one
- since 1.23: `href` of `inertia-rsc/navigation`
- since 1.24: `scriptLimit` of the plugin. The text with the sizes is not covered
- since 1.25: the command `npx inertia-rsc upgrade`, but not the words it prints
- since 1.25: `hydrated`, `streamed` and `barriers` of `inertia-rsc/playwright`. The texts of what `barriers` finds are axe's, and not covered
- the command `inertia-rsc props`, with `--check` and `--client-dir`

**In `.rsx` files**

- JSX as in React, `<Suspense>`, `<Link>`, `key`, `ssrFallback`, `{...values}`
- `<Head>`, `<Form>`, `<Link prefetch="shell">` and `dangerouslySetInnerHTML`, since 1.4
- `<Slot>`, `<Script>`, and `into`, `onNavigate` and `transitionTypes` of `<Link>`, since 1.5. `whenVisible` of `<Link>`, since 1.18. `<Image>`, `style` as a text
  on elements, and `.mdx` files, since 1.6
- a `Promise` prop of a client component takes a future of the value or of a `Result`, since 1.3
- `<Card />` calls `Card` with a `CardProps`, and what is inside it is the field `children`
- the names of modules and components that come from files and folders. The name `client` in
  an `.rsx` module is taken

**Between the parts.** The Rust crates and the npm package must have the same version. What
they send each other, the headers, `client-props.json` and the files in
`resources/js/server` are written and read by them only.

**Other packages.** `inertia-rsc` 1.x follows new versions of laravel-rust, which is not at
1.0 itself: a minor version can ask for a newer one, and its types (`laravel::Result`,
`Request`) are in this interface. React's versions are pinned, because the format between
server and browser is not covered by React's own promises.

`client::Name { .. }`, for objects given to client components by hand, can break when the
`.tsx` type gets another field, so it is not covered.

`inertia_rsc::rust_rsc` is what compiled `.rsx` files call. It is not covered.
