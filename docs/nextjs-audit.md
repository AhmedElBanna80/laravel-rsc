# Every Next.js page, and where its feature is

Made on 2026-12-28 from the 318 pages for the App Router in <https://nextjs.org/docs/llms.txt>.
`node scripts/nextjs-pages.mjs` compares this file with that list, and names the pages that are new.

| Where | Pages | What it means |
|---|---|---|
| Here | 129 | This library has it, or it needs nothing but this library |
| Laravel | 48 | Laravel Rust, or the web server in front of it, does it |
| Inertia | 11 | Inertia does it |
| Vite | 22 | Vite or one of its plugins does it |
| Guide | 25 | A page without a feature of its own |
| Not for us | 83 | It is about Next.js itself, its bundlers, or hosting |
| Missing | 0 | It would be useful here, and is not there |

"Here" does not mean that it is equal in everything. The differences are in the tables below and in
[from-nextjs.md](from-nextjs.md). The largest three: `connection()` is written by hand, the visitor's
part of a stored page comes with a second request, and a shell is fetched for each address.
What Laravel, Inertia and Vite do was read in their documentation or source, and mostly not tested here.

## Built in 1.25

| Next.js | Here |
|---|---|
| `next upgrade` | `npx inertia-rsc@latest upgrade`: it changes the versions, and names what must be changed by hand. It does not rewrite code |
| TypeScript errors while developing | Those of client components are on the page. Warnings of the Rust compiler are in the terminal |
| The rules for accessibility of `eslint-config-next` | The compiler warns about markup in `.rsx` and `.mdx` that keeps people from using a page |
| Tests with Playwright | `hydrated`, `streamed` and `barriers`, for the app's own tests |

## Built in 1.24

| Next.js | Here |
|---|---|
| Sizes of the scripts in `next build` | Each build prints them, and `scriptLimit` stops it. Pages written in Rust add none, and Vite does not know their names |
| Supported browsers | Chromium 112 and Firefox 113 are tested each week. No old Safari is |
| Accessibility | The examples are checked with axe. Nobody has tried them with a screen reader |

## Built in 1.23

| Next.js | Here |
|---|---|
| `searchParams` | `#[page_query]`: one struct for the page and its links. `typedRoutes` checks only the path |
| Fast Refresh | A new or moved tag without Rust code in it too is on the page before the build, also around Rust code |
| Self-hosting, with its `Dockerfile` | [A guide](deploying.md) and container files, tested on GitHub. Not tried on a real host |

## Built in 1.22

| Next.js | Here |
|---|---|
| Fast Refresh | A changed text or a plain attribute is on the page in less than half a second. Rust code and components still wait for the build |
| `basePath` with `output: 'export'` | `export_pages_under`. Not tried with a real host |

## Built in 1.21

| Next.js | Here |
|---|---|
| Nested `<Suspense>` over the stream of a model, by hand | `text_stream`, which also takes what Laravel's AI streams |
| `output: 'export'` | `export_pages` in a command |

## Built in 1.20

| Next.js | Here |
|---|---|
| Pages that follow changes, with a service of others | Now also what is open in a `<Slot>`, and a page that the visitor goes back to |

## Built in 1.19

| Next.js | Here |
|---|---|
| Pages that follow changes, with a service of others | Server content as a live prop of Inertia, with Laravel's broadcasts |
| A page that cannot be fetched is loaded by the browser | The same after an action that redirects |

## Built in 1.18

| Next.js | Here |
|---|---|
| `AGENTS.md` of `create-next-app` | A skill that `init` adds, for the installed version |
| Infinite scrolling, by hand | `LongList` and `<Link whenVisible>` |

## Built in 1.8

| Next.js | Here |
|---|---|
| Route announcer | A visit is read out: the title, the first heading, or the address |
| CDN caching of static pages | `#[stored_page(cdn)]`, and an address of its own for visits |
| `instant`, `instant()` of `@next/playwright` | A warning in the console, `rsc.instant(false)`, `inertia-rsc/playwright` |
| `loader`, `loaderFile` | `loader` on `<Image>`, `imageLoader` in `vite.config.ts` |
| `htmlLimitedBots` | `crawlers = [...]` of `install!` |
| `useServerInsertedHTML` | The same |
| `webVitalsAttribution` | The same |

## Built in 1.5 to 1.7

| # | Next.js | Here | Version |
|---|---|---|---|
| 1 | `usePathname`, `useSearchParams`, `useParams`, `useRouter`, `useSelectedLayoutSegment(s)` | The same hooks, from `inertia-rsc/navigation`, on top of Inertia's router | 1.5 |
| 2 | `useLinkStatus` | The same, inside the built-in `<Link>` | 1.5 |
| 3 | `<Link onNavigate>`, `transitionTypes`, view transitions | On the built-in `<Link>` | 1.5 |
| 4 | `catchError` | The same, from `inertia-rsc/error-boundary` | 1.5 |
| 5 | `not-found`, `forbidden`, `unauthorized` inside a page that is already streaming | The status reaches the error boundary; the page gets `noindex` | 1.5 |
| 6 | `next/dynamic`, `ssr: false` | `dynamic` from `inertia-rsc/dynamic` | 1.5 |
| 7 | `next/script` | Built-in `<Script strategy>` | 1.5 |
| 8 | `useReportWebVitals` | The same, from `inertia-rsc/web-vitals` | 1.5 |
| 9 | `useOffline`, retry when the connection is back | The same, from `inertia-rsc/offline` | 1.5 |
| 10 | Parallel and intercepting routes: a link that opens in a modal, with an address of its own | `<Link into="modal">` and `<Slot name="modal">` | 1.5 |
| 11 | `next/image`, the image optimizer | Built-in `<Image>`, and a route that resizes | 1.6 |
| 12 | `ImageResponse`, `opengraph-image` | `ImageResponse` from Rust markup, without a browser | 1.6 |
| 13 | `sitemap`, `generateSitemaps`, `robots`, `manifest` | Rust types that a route returns | 1.6 |
| 14 | MDX | `.mdx` files next to `.rsx` files | 1.6 |
| 15 | Static generation, `generateStaticParams`, ISR, partial prerendering | A route that is marked as the same for everyone: its page is stored and its slow parts still stream | 1.7 |
| 16 | `connection()`, `io()` | `connection().await` keeps a part out of what is stored | 1.7 |
| 17 | Draft mode | `draft_mode()`; cached functions and stored pages are then passed by | 1.7 |
| 18 | `'use cache: private'`, `'use cache: remote'`, `cacheHandlers`, own `cacheLife` profiles | Options of `#[use_cache]` | 1.7 |
| 19 | Actions written inside a component that capture its variables, encrypted | `#[action]` in a component, with `Sealed` arguments that are encrypted | 1.7 |
| 20 | `onRequestError`, `register` | A hook with the error and where it happened | 1.7 |
| 21 | `revalidatePath` | For stored pages | 1.7 |
| 22 | `taint` | A wrapper that cannot be sent to the browser | 1.7 |

## Built before (1.0 to 1.4)

Server and client components, streaming, server actions, `use cache`, `cacheTag`, `cacheLife`,
`updateTag`, `revalidateTag`, `cache`, `use(promise)`, `<Link>`, prefetched shells, `<Form>`, `<Activity>`,
metadata, `after`, `refresh`, error boundaries, Fast Refresh. See [from-nextjs.md](from-nextjs.md).

## Every page

### app/getting-started

| Page | Where | How |
|---|---|---|
| `app/getting-started/caching` | Here | `#[use_cache]`, `cache_life`, `cache_tag`, `update_tag`, `revalidate_tag` |
| `app/getting-started/css` | Vite | CSS Modules, Tailwind and global CSS |
| `app/getting-started/deploying` | Here | `docs/deploying.md`, with a container file |
| `app/getting-started/error-handling` | Here | `ErrorBoundary`, `errorFallback`, statuses |
| `app/getting-started/fetching-data` | Here | `async fn` components, `<Suspense>`, `use(promise)`, `#[once_per_request]` |
| `app/getting-started/fonts` | Vite | `fonts` of `laravel-vite-plugin` |
| `app/getting-started/images` | Here | `<Image>` |
| `app/getting-started/installation` | Guide | README, "Set up" |
| `app/getting-started/layouts-and-pages` | Inertia | Pages and persistent layouts, with routes from Laravel |
| `app/getting-started/linking-and-navigating` | Here | `<Link>`, `prefetch="shell"`, streaming |
| `app/getting-started/metadata-and-og-images` | Here | `<Head>`, `ImageResponse` |
| `app/getting-started/mutating-data` | Here | `#[action]` |
| `app/getting-started/project-structure` | Laravel | Laravel's folders, with `resources/rsx` |
| `app/getting-started/proxy` | Laravel | Middleware |
| `app/getting-started/revalidating` | Here | `#[use_cache]`, `cache_life`, `cache_tag`, `update_tag`, `revalidate_tag` |
| `app/getting-started/route-handlers` | Laravel | Routes |
| `app/getting-started/server-and-client-components` | Here | `.rsx` and `.tsx` files |
| `app/getting-started/upgrading` | Here | `npx inertia-rsc@latest upgrade`, since 1.25 |

### app/guides

| Page | Where | How |
|---|---|---|
| `app/guides/adopting-partial-prefetching` | Here | `<Link prefetch="shell">`. One shell for each address, not for each route |
| `app/guides/ai-agents` | Here | `npx inertia-rsc init` adds a guide for coding agents to an app that has such guides |
| `app/guides/ai-agents/react-introspection` | Not for us | Files and tools for AI agents |
| `app/guides/ai-models` | Laravel | Laravel's AI package |
| `app/guides/analytics` | Here | `useReportWebVitals` |
| `app/guides/authentication` | Laravel | Guards, sessions, middleware |
| `app/guides/authentication-with-cache-components` | Here | `connection().await` in a stored page |
| `app/guides/backend-for-frontend` | Laravel | Routes |
| `app/guides/background-jobs` | Laravel | Queues. `after` for short work |
| `app/guides/building` | Guide | `cargo build`, `vite build`, `store_pages` |
| `app/guides/caching-without-cache-components` | Here | The older model. `#[stored_page]` and `#[use_cache]` do its work |
| `app/guides/cdn-caching` | Here | `#[stored_page(cdn)]`, and `on_expire` tells the CDN when a page changes |
| `app/guides/ci-build-caching` | Not for us | Of `.next/cache`. Cargo and Vite have their own |
| `app/guides/client-side-data-fetching` | Inertia | Any React library works in a client component; Inertia has partial reloads, polling and `useHttp` |
| `app/guides/client-side-data-fetching/swr` | Inertia | Any React library works in a client component; Inertia has partial reloads, polling and `useHttp` |
| `app/guides/client-side-data-fetching/tanstack-query` | Inertia | Any React library works in a client component; Inertia has partial reloads, polling and `useHttp` |
| `app/guides/content-security-policy` | Here | Laravel's CSP nonce reaches our scripts and `<Script>` |
| `app/guides/css-in-js` | Here | `useServerInsertedHTML` |
| `app/guides/custom-server` | Laravel | The app is the server |
| `app/guides/custom-webpack` | Not for us | Vite is the bundler |
| `app/guides/data-security` | Here | Checked props, `Tainted`, `Sealed`, errors by id |
| `app/guides/debugging` | Guide | Errors name the line in the `.rsx` file |
| `app/guides/deploying-to-platforms` | Not for us | For hosting companies |
| `app/guides/devtools` | Not for us | The overlay of Next.js. Compiler errors are on the page, and warnings in the console |
| `app/guides/draft-mode` | Here | `draft_mode()` |
| `app/guides/environment-variables` | Laravel | `.env`, and Vite's `VITE_` variables |
| `app/guides/forms` | Here | `<form action={…}>`, `<Form>`, `useActionState` |
| `app/guides/how-revalidation-works` | Here | The design document, "Caching" |
| `app/guides/incremental-static-regeneration` | Here | `#[stored_page]` with `cache_life` |
| `app/guides/incremental-static-regeneration-cache-components` | Here | `#[stored_page]` with `cache_life` |
| `app/guides/instant-navigation` | Here | `<Link prefetch="shell">`, a warning in the console, `instant` from `inertia-rsc/playwright`. The warning measures a wait; Next.js proves it from the code |
| `app/guides/instrumentation` | Here | `on_request_error`, Laravel's `booted` |
| `app/guides/interactive-apps` | Here | Streaming, `useOptimistic`, `useActionState` |
| `app/guides/internationalization` | Laravel | Translations and `lang::locale` |
| `app/guides/json-ld` | Here | `<script type="application/ld+json" dangerouslySetInnerHTML={json}>` |
| `app/guides/keeping-pages-static` | Here | `#[stored_page(static)]`, since 1.11 |
| `app/guides/lazy-loading` | Here | `dynamic`, and `lazy` in `vite.config.ts` |
| `app/guides/local-development` | Guide | README, "While you develop" |
| `app/guides/mcp` | Not for us | A server for AI agents |
| `app/guides/mdx` | Here | `.mdx` files |
| `app/guides/memory-usage` | Not for us | Of the Next.js build |
| `app/guides/migrating` | Not for us | Moving an app to Next.js or Turbopack. `docs/from-nextjs.md` is for the other direction |
| `app/guides/migrating-to-cache-components` | Not for us | Between two models of Next.js |
| `app/guides/migrating/app-router-migration` | Not for us | Moving an app to Next.js or Turbopack. `docs/from-nextjs.md` is for the other direction |
| `app/guides/migrating/from-create-react-app` | Not for us | Moving an app to Next.js or Turbopack. `docs/from-nextjs.md` is for the other direction |
| `app/guides/migrating/from-vite` | Not for us | Moving an app to Next.js or Turbopack. `docs/from-nextjs.md` is for the other direction |
| `app/guides/migrating/turbopack` | Not for us | Moving an app to Next.js or Turbopack. `docs/from-nextjs.md` is for the other direction |
| `app/guides/multi-tenant` | Laravel | Domains in routes |
| `app/guides/multi-zones` | Laravel | Several apps behind one web server |
| `app/guides/offline-support` | Here | `offline: true`, `useOffline` |
| `app/guides/open-telemetry` | Laravel | Laravel's `tracing` |
| `app/guides/optimizing-prefetching` | Here | `<Link prefetch>`, `router.prefetch` |
| `app/guides/optimizing-the-static-shell` | Here | `<Suspense>` low in the page, `#[use_cache]` |
| `app/guides/package-bundling` | Vite | Each build tells what every page loads and what is fetched later, and `scriptLimit` stops one that grew too large. To look inside, any analyzer for Rolldown |
| `app/guides/ppr-platform-guide` | Not for us | For hosting companies |
| `app/guides/prefetching` | Here | `<Link prefetch>`, `router.prefetch` |
| `app/guides/preserving-ui-state` | Here | `keepPages` |
| `app/guides/preventing-flash-before-hydration` | Here | A script in Laravel's root view, or `<Script strategy="beforeInteractive">` |
| `app/guides/production-checklist` | Guide | README, "Limits" |
| `app/guides/progressive-web-apps` | Here | `WebManifest`. A service worker is a file in `public` |
| `app/guides/public-static-pages` | Here | `#[stored_page]` |
| `app/guides/redirecting` | Here | `redirect` in actions and components; Laravel's `Redirect` |
| `app/guides/rendering-philosophy` | Guide | The design document |
| `app/guides/request-insights` | Here | In part, since 1.10: async components in the browser's Performance panel. Queries are only in Laravel's `tracing` |
| `app/guides/sass` | Vite | With the package `sass-embedded` |
| `app/guides/scripts` | Here | `<Script>` |
| `app/guides/self-hosting` | Here | `docs/deploying.md`, and Laravel's own guide |
| `app/guides/server-actions` | Here | `#[action]` |
| `app/guides/server-and-client-boundary` | Here | Checked props, `children` through client components |
| `app/guides/single-page-applications` | Inertia | That is what Inertia makes |
| `app/guides/static-exports` | Here | `export_pages`, for pages that are the same for everyone |
| `app/guides/streaming` | Here | `<Suspense>` |
| `app/guides/tailwind-v3-css` | Vite | Tailwind |
| `app/guides/testing` | Guide | Laravel's tests for pages, and any JavaScript test tool for client components |
| `app/guides/testing/cypress` | Guide | Laravel's tests for pages, and any JavaScript test tool for client components |
| `app/guides/testing/jest` | Guide | Laravel's tests for pages, and any JavaScript test tool for client components |
| `app/guides/testing/playwright` | Here | `inertia-rsc/playwright`: `instant`, and since 1.25 `hydrated`, `streamed` and `barriers` |
| `app/guides/testing/vitest` | Guide | Laravel's tests for pages, and any JavaScript test tool for client components |
| `app/guides/third-party-libraries` | Here | `inertia-rsc/third-parties`, since 1.14. It waits for the visitor's consent |
| `app/guides/upgrading` | Not for us | Of Next.js itself |
| `app/guides/upgrading/agent-upgrade` | Not for us | Of Next.js itself |
| `app/guides/upgrading/codemods` | Not for us | Of Next.js itself |
| `app/guides/upgrading/version-14` | Not for us | Of Next.js itself |
| `app/guides/upgrading/version-15` | Not for us | Of Next.js itself |
| `app/guides/upgrading/version-16` | Not for us | Of Next.js itself |
| `app/guides/videos` | Here | `<video>` and `<iframe>`, in a `<Suspense>` |
| `app/guides/view-transitions` | Here | `viewTransition` and `transitionTypes` on `<Link>` |

### app/api-reference/directives

| Page | Where | How |
|---|---|---|
| `app/api-reference/directives/use-cache` | Here | `#[use_cache]`, `#[stored_page]` |
| `app/api-reference/directives/use-cache-private` | Here | `#[use_cache(private)]`. Kept on the server, not in the browser |
| `app/api-reference/directives/use-cache-remote` | Here | `#[use_cache(store = "redis")]` |
| `app/api-reference/directives/use-client` | Here | The folder of client components |
| `app/api-reference/directives/use-server` | Here | `#[action]` |

### app/api-reference/components

| Page | Where | How |
|---|---|---|
| `app/api-reference/components/font` | Vite | `fonts` of `laravel-vite-plugin` |
| `app/api-reference/components/form` | Here | `<Form>` |
| `app/api-reference/components/image` | Here | `<Image>`, also with `loader`. `onLoad` and the like are for client components |
| `app/api-reference/components/link` | Here | `<Link>` |
| `app/api-reference/components/script` | Here | `<Script>`, without `worker` |

### app/api-reference/file-conventions

| Page | Where | How |
|---|---|---|
| `app/api-reference/file-conventions/default` | Here | A `<Slot>` without a page in it is empty |
| `app/api-reference/file-conventions/dynamic-routes` | Laravel | Routes |
| `app/api-reference/file-conventions/error` | Here | `errorFallback` of `<Rsc>`, `ErrorBoundary` |
| `app/api-reference/file-conventions/forbidden` | Here | `laravel::abort(…)`: Laravel's error page, or the status in `ErrorBoundary` |
| `app/api-reference/file-conventions/instrumentation` | Here | `on_request_error`, Laravel's `booted` |
| `app/api-reference/file-conventions/instrumentation-client` | Inertia | `app.tsx` runs first, and Inertia's `router.on('start')` tells of each visit |
| `app/api-reference/file-conventions/intercepting-routes` | Here | `<Slot>` and `<Link into>`. Not several slots that each have an address of their own |
| `app/api-reference/file-conventions/layout` | Inertia | Persistent layouts |
| `app/api-reference/file-conventions/loading` | Here | A `<Suspense>` around the content |
| `app/api-reference/file-conventions/mdx-components` | Here | `mdx_components` in `build.rs` |
| `app/api-reference/file-conventions/metadata` | Guide | The overview of this group |
| `app/api-reference/file-conventions/metadata/app-icons` | Laravel | Files in `public`, and `<link rel="icon">` in the root view |
| `app/api-reference/file-conventions/metadata/manifest` | Here | `WebManifest`, `RobotsTxt`, `Sitemap` |
| `app/api-reference/file-conventions/metadata/opengraph-image` | Here | `ImageResponse` |
| `app/api-reference/file-conventions/metadata/robots` | Here | `WebManifest`, `RobotsTxt`, `Sitemap` |
| `app/api-reference/file-conventions/metadata/sitemap` | Here | `WebManifest`, `RobotsTxt`, `Sitemap` |
| `app/api-reference/file-conventions/not-found` | Here | `laravel::abort(…)`: Laravel's error page, or the status in `ErrorBoundary` |
| `app/api-reference/file-conventions/page` | Inertia | Pages |
| `app/api-reference/file-conventions/parallel-routes` | Here | `<Slot>` and `<Link into>`. Not several slots that each have an address of their own |
| `app/api-reference/file-conventions/proxy` | Laravel | Middleware |
| `app/api-reference/file-conventions/proxy-go` | Not for us | Go code in a Next.js app |
| `app/api-reference/file-conventions/public-folder` | Laravel | The same folder |
| `app/api-reference/file-conventions/route` | Laravel | Routes |
| `app/api-reference/file-conventions/route-go` | Not for us | Go code in a Next.js app |
| `app/api-reference/file-conventions/route-groups` | Laravel | Routes |
| `app/api-reference/file-conventions/route-segment-config` | Guide | The overview of this group |
| `app/api-reference/file-conventions/route-segment-config/dynamicParams` | Laravel | A condition on the route, or `abort(404)` in the handler |
| `app/api-reference/file-conventions/route-segment-config/ensureStatic` | Here | See `keeping-pages-static` |
| `app/api-reference/file-conventions/route-segment-config/instant` | Here | `rsc.instant(false)`. There are no levels |
| `app/api-reference/file-conventions/route-segment-config/maxDuration` | Laravel | The middleware `Timeout` |
| `app/api-reference/file-conventions/route-segment-config/preferredRegion` | Not for us | For hosting on Vercel and the edge runtime |
| `app/api-reference/file-conventions/route-segment-config/prefetch` | Here | On the link: `prefetch="shell"` or `prefetch` |
| `app/api-reference/file-conventions/route-segment-config/runtime` | Not for us | For hosting on Vercel and the edge runtime |
| `app/api-reference/file-conventions/src-folder` | Not for us | A folder of Next.js |
| `app/api-reference/file-conventions/template` | Inertia | A layout with a `key` |
| `app/api-reference/file-conventions/unauthorized` | Here | `laravel::abort(…)`: Laravel's error page, or the status in `ErrorBoundary` |

### app/api-reference/functions

| Page | Where | How |
|---|---|---|
| `app/api-reference/functions/after` | Here | `after` |
| `app/api-reference/functions/cacheLife` | Here | `cache_life`. `stale`, for the browser, is `cacheFor` on the link |
| `app/api-reference/functions/cacheTag` | Here | `cache_tag` |
| `app/api-reference/functions/catchError` | Here | The same |
| `app/api-reference/functions/connection` | Here | `connection().await`, written by hand: Rust cannot see that a part needs it |
| `app/api-reference/functions/cookies` | Laravel | Extractors; `connection().await.extract()` in a stored page |
| `app/api-reference/functions/draft-mode` | Here | `draft_mode()` |
| `app/api-reference/functions/fetch` | Here | A request in a `#[use_cache]` function. Laravel's HTTP client does not cache by itself |
| `app/api-reference/functions/forbidden` | Here | `laravel::abort(…)` |
| `app/api-reference/functions/generate-image-metadata` | Laravel | A route with a parameter |
| `app/api-reference/functions/generate-metadata` | Here | `<Head>`. The `viewport` tag is in the root view |
| `app/api-reference/functions/generate-sitemaps` | Here | `SitemapIndex` |
| `app/api-reference/functions/generate-static-params` | Here | `#[stored_page(paths = …)]` |
| `app/api-reference/functions/generate-viewport` | Here | `<Head>`. The `viewport` tag is in the root view |
| `app/api-reference/functions/headers` | Laravel | Extractors; `connection().await.extract()` in a stored page |
| `app/api-reference/functions/image-optimizer-transform` | Not for us | The optimizer as a Node module. Ours is part of the Rust app |
| `app/api-reference/functions/image-response` | Here | `ImageResponse` |
| `app/api-reference/functions/io` | Here | `connection().await`, written by hand: Rust cannot see that a part needs it |
| `app/api-reference/functions/navigation` | Here | What is in a `<Suspense>` is never in a prefetched shell |
| `app/api-reference/functions/next-request` | Laravel | `Request` and `Response` |
| `app/api-reference/functions/next-response` | Laravel | `Request` and `Response` |
| `app/api-reference/functions/next-root-params` | Laravel | `request.route` parameters; `useParams` in a client component |
| `app/api-reference/functions/not-found` | Here | `laravel::abort(…)` |
| `app/api-reference/functions/permanentRedirect` | Laravel | `Redirect` with status 301 or 308, in the handler. `redirect` in a component is a temporary one |
| `app/api-reference/functions/prefetch` | Here | What is in a `<Suspense>` is never in a prefetched shell |
| `app/api-reference/functions/redirect` | Here | `redirect` |
| `app/api-reference/functions/refresh` | Here | After each action, unless it calls `skip_refresh` |
| `app/api-reference/functions/revalidatePath` | Here | `revalidate_path` |
| `app/api-reference/functions/revalidateTag` | Here | `revalidate_tag`, `update_tag` |
| `app/api-reference/functions/unauthorized` | Here | `laravel::abort(…)` |
| `app/api-reference/functions/unstable_cache` | Not for us | Replaced in Next.js by `'use cache'` and `connection` |
| `app/api-reference/functions/unstable_noStore` | Not for us | Replaced in Next.js by `'use cache'` and `connection` |
| `app/api-reference/functions/unstable_rethrow` | Not for us | Rust has results, not thrown redirects: `?` passes them on |
| `app/api-reference/functions/updateTag` | Here | `revalidate_tag`, `update_tag` |
| `app/api-reference/functions/use-link-status` | Here | The same |
| `app/api-reference/functions/use-offline` | Here | The same |
| `app/api-reference/functions/use-params` | Here | The same, from `inertia-rsc/navigation` |
| `app/api-reference/functions/use-pathname` | Here | The same, from `inertia-rsc/navigation` |
| `app/api-reference/functions/use-report-web-vitals` | Here | The same |
| `app/api-reference/functions/use-router` | Here | The same, from `inertia-rsc/navigation` |
| `app/api-reference/functions/use-search-params` | Here | The same, from `inertia-rsc/navigation` |
| `app/api-reference/functions/use-selected-layout-segment` | Here | The same, from `inertia-rsc/navigation` |
| `app/api-reference/functions/use-selected-layout-segments` | Here | The same, from `inertia-rsc/navigation` |
| `app/api-reference/functions/use-server-inserted-html` | Here | The same, from `inertia-rsc/navigation` |
| `app/api-reference/functions/userAgent` | Laravel | `Request` and `Response` |

### app/api-reference/config

| Page | Where | How |
|---|---|---|
| `app/api-reference/config/eslint` | Not for us | The plugin and the rules of Next.js |
| `app/api-reference/config/next-config-js` | Guide | The overview of this group |
| `app/api-reference/config/next-config-js/adapterPath` | Not for us | For hosting companies. An old page after a deploy: Inertia's version and our build id |
| `app/api-reference/config/next-config-js/agentFeedback` | Not for us | For AI agents |
| `app/api-reference/config/next-config-js/agentRules` | Not for us | For AI agents |
| `app/api-reference/config/next-config-js/agentUpgrade` | Not for us | For AI agents |
| `app/api-reference/config/next-config-js/allowedDevOrigins` | Vite | `server.cors` |
| `app/api-reference/config/next-config-js/appDir` | Not for us | Of older versions |
| `app/api-reference/config/next-config-js/assetPrefix` | Laravel | `ASSET_URL`, since Laravel Rust 0.7, when the scripts are built and where the app runs. Tested, also with a component that is loaded later |
| `app/api-reference/config/next-config-js/authInterrupts` | Here | Always on |
| `app/api-reference/config/next-config-js/basePath` | Laravel | The prefix of a route group. A trailing slash is ignored. Links are written with it. For pages as files: `export_pages_under` |
| `app/api-reference/config/next-config-js/cacheComponents` | Here | Always on. `keepPages` for its effect on pages that were left |
| `app/api-reference/config/next-config-js/cacheHandlers` | Laravel | The cache stores |
| `app/api-reference/config/next-config-js/cacheLife` | Here | `CacheLife::profile` |
| `app/api-reference/config/next-config-js/cacheMaxMemorySize` | Laravel | The cache stores |
| `app/api-reference/config/next-config-js/compress` | Laravel | A layer of `tower-http`, `CacheHeaders::etag()`, and Laravel's HTTP client. It sends no such header |
| `app/api-reference/config/next-config-js/crossOrigin` | Here | `crossOrigin` on a `<Script>` |
| `app/api-reference/config/next-config-js/cssChunking` | Vite | `build.cssCodeSplit`, `css.transformer`, plugins |
| `app/api-reference/config/next-config-js/deploymentId` | Not for us | For hosting companies. An old page after a deploy: Inertia's version and our build id |
| `app/api-reference/config/next-config-js/devIndicators` | Not for us | Of the dev server of Next.js |
| `app/api-reference/config/next-config-js/distDir` | Not for us | Of the build of Next.js. `out_dir` and file names are options of Cargo and Vite |
| `app/api-reference/config/next-config-js/enablePrerenderSourceMaps` | Vite | `build.sourcemap` |
| `app/api-reference/config/next-config-js/env` | Laravel | `.env` |
| `app/api-reference/config/next-config-js/expireTime` | Here | The second time of `CacheLife` |
| `app/api-reference/config/next-config-js/exportPathMap` | Not for us | Of older versions |
| `app/api-reference/config/next-config-js/exposeTestingApiInProductionBuild` | Here | `instant` works with any build |
| `app/api-reference/config/next-config-js/generateBuildId` | Not for us | Of the build of Next.js. `out_dir` and file names are options of Cargo and Vite |
| `app/api-reference/config/next-config-js/generateEtags` | Laravel | A layer of `tower-http`, `CacheHeaders::etag()`, and Laravel's HTTP client. It sends no such header |
| `app/api-reference/config/next-config-js/headers` | Laravel | Routes and middleware |
| `app/api-reference/config/next-config-js/htmlLimitedBots` | Here | `crawlers = [...]` of `install!` |
| `app/api-reference/config/next-config-js/httpAgentOptions` | Laravel | A layer of `tower-http`, `CacheHeaders::etag()`, and Laravel's HTTP client. It sends no such header |
| `app/api-reference/config/next-config-js/images` | Here | `Images::new()` for our optimizer, `imageLoader` in `vite.config.ts` for another one |
| `app/api-reference/config/next-config-js/incrementalCacheHandlerPath` | Laravel | The cache stores |
| `app/api-reference/config/next-config-js/inlineCss` | Vite | `build.cssCodeSplit`, `css.transformer`, plugins |
| `app/api-reference/config/next-config-js/instrumentationClientInject` | Not for us | For plugins of `next.config.js` |
| `app/api-reference/config/next-config-js/instrumentationInject` | Not for us | For plugins of `next.config.js` |
| `app/api-reference/config/next-config-js/logging` | Laravel | Laravel's log |
| `app/api-reference/config/next-config-js/mdxRs` | Here | `.mdx` is compiled in Rust |
| `app/api-reference/config/next-config-js/onDemandEntries` | Not for us | Of the dev server of Next.js |
| `app/api-reference/config/next-config-js/optimizePackageImports` | Vite | Dependencies and `ssr.external` |
| `app/api-reference/config/next-config-js/output` | Here | `export_pages` for `'export'`, and Vite's `ssr.noExternal` for `'standalone'` |
| `app/api-reference/config/next-config-js/outputHashSalt` | Not for us | Of the build of Next.js. `out_dir` and file names are options of Cargo and Vite |
| `app/api-reference/config/next-config-js/pageExtensions` | Not for us | Of the build of Next.js. `out_dir` and file names are options of Cargo and Vite |
| `app/api-reference/config/next-config-js/partialPrefetching` | Here | `<Link prefetch="shell">` is one request for each address |
| `app/api-reference/config/next-config-js/poweredByHeader` | Laravel | A layer of `tower-http`, `CacheHeaders::etag()`, and Laravel's HTTP client. It sends no such header |
| `app/api-reference/config/next-config-js/prefetchInlining` | Here | `<Link prefetch="shell">` is one request for each address |
| `app/api-reference/config/next-config-js/productionBrowserSourceMaps` | Vite | `build.sourcemap` |
| `app/api-reference/config/next-config-js/proxyClientMaxBodySize` | Laravel | The middleware `LimitBody` |
| `app/api-reference/config/next-config-js/reactCompiler` | Vite | Its Babel plugin |
| `app/api-reference/config/next-config-js/reactMaxHeadersLength` | Not for us | We send no such headers |
| `app/api-reference/config/next-config-js/reactStrictMode` | Inertia | `<StrictMode>` in `setup` |
| `app/api-reference/config/next-config-js/redirects` | Laravel | Routes and middleware |
| `app/api-reference/config/next-config-js/rewrites` | Laravel | Routes and middleware |
| `app/api-reference/config/next-config-js/sassOptions` | Vite | `css.preprocessorOptions` |
| `app/api-reference/config/next-config-js/serverActions` | Laravel | The checks for forged requests and the limit on the size of a request |
| `app/api-reference/config/next-config-js/serverComponentsHmrCache` | Not for us | Of the dev server of Next.js |
| `app/api-reference/config/next-config-js/serverExternalPackages` | Vite | Dependencies and `ssr.external` |
| `app/api-reference/config/next-config-js/skipProxyUrlNormalize` | Laravel | The prefix of a route group. A trailing slash is ignored |
| `app/api-reference/config/next-config-js/skipTrailingSlashRedirect` | Laravel | The prefix of a route group. A trailing slash is ignored |
| `app/api-reference/config/next-config-js/staleTimes` | Inertia | `cacheFor` on a link |
| `app/api-reference/config/next-config-js/staticGeneration` | Here | `store_pages` makes them one after another. There are no options |
| `app/api-reference/config/next-config-js/supportsImmutableAssets` | Not for us | For hosting companies. An old page after a deploy: Inertia's version and our build id |
| `app/api-reference/config/next-config-js/taint` | Here | `Tainted<T>` |
| `app/api-reference/config/next-config-js/trailingSlash` | Laravel | The prefix of a route group. A trailing slash is ignored |
| `app/api-reference/config/next-config-js/transpilePackages` | Vite | Dependencies and `ssr.external` |
| `app/api-reference/config/next-config-js/turbopack` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackChunking` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackFileSystemCache` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackGc` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackIgnoreIssue` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackLazyDynamicImports` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackLazyDynamicImportsSSR` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackLocalPostcssConfig` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackMemoryEviction` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackPluginRuntimeStrategy` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackRustReactCompiler` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/turbopackSeedCacheFromWorktree` | Not for us | Vite is the bundler |
| `app/api-reference/config/next-config-js/typedRoutes` | Here | `check_links!` in a test, for `.rsx` files, and `app-routes.d.ts` for TypeScript. Next.js checks the path; here `#[page_query]` also types the part after `?` |
| `app/api-reference/config/next-config-js/typescript` | Vite | `tsc` in your build |
| `app/api-reference/config/next-config-js/urlImports` | Vite | Dependencies and `ssr.external` |
| `app/api-reference/config/next-config-js/useLightningcss` | Vite | `build.cssCodeSplit`, `css.transformer`, plugins |
| `app/api-reference/config/next-config-js/useOffline` | Here | `offline: true` |
| `app/api-reference/config/next-config-js/useTypeScriptCli` | Vite | `tsc` in your build |
| `app/api-reference/config/next-config-js/webVitalsAttribution` | Here | The same, in `vite.config.ts` |
| `app/api-reference/config/next-config-js/webpack` | Not for us | Vite is the bundler |
| `app/api-reference/config/typescript` | Not for us | The plugin and the rules of Next.js |

### app/api-reference/adapters

| Page | Where | How |
|---|---|---|
| `app/api-reference/adapters/api-reference` | Not for us | For hosting companies |
| `app/api-reference/adapters/configuration` | Not for us | For hosting companies |
| `app/api-reference/adapters/creating-an-adapter` | Not for us | For hosting companies |
| `app/api-reference/adapters/immutable-static-assets` | Not for us | For hosting companies |
| `app/api-reference/adapters/implementing-ppr-in-an-adapter` | Not for us | For hosting companies |
| `app/api-reference/adapters/invoking-entrypoints` | Not for us | For hosting companies |
| `app/api-reference/adapters/output-types` | Not for us | For hosting companies |
| `app/api-reference/adapters/routing-information` | Not for us | For hosting companies |
| `app/api-reference/adapters/routing-with-next-routing` | Not for us | For hosting companies |
| `app/api-reference/adapters/runtime-integration` | Not for us | For hosting companies |
| `app/api-reference/adapters/supported-providers` | Not for us | For hosting companies |
| `app/api-reference/adapters/testing-adapters` | Not for us | For hosting companies |
| `app/api-reference/adapters/use-cases` | Not for us | For hosting companies |

### The others

| Page | Where | How |
|---|---|---|
| `app/api-reference` | Guide | The overview of this group |
| `app/api-reference/adapters` | Guide | The overview of this group |
| `app/api-reference/cli` | Guide | The overview of this group |
| `app/api-reference/cli/create-next-app` | Not for us | Laravel's installer and commands |
| `app/api-reference/cli/next` | Not for us | Laravel's installer and commands |
| `app/api-reference/components` | Guide | The overview of this group |
| `app/api-reference/config` | Guide | The overview of this group |
| `app/api-reference/directives` | Guide | The overview of this group |
| `app/api-reference/edge` | Not for us | Another runtime |
| `app/api-reference/file-conventions` | Guide | The overview of this group |
| `app/api-reference/functions` | Guide | The overview of this group |
| `app/api-reference/turbopack` | Not for us | Vite is the bundler |
| `app/getting-started` | Guide | The overview of this group |
| `app/glossary` | Guide | `docs/from-nextjs.md` has the words side by side |
| `app/guides` | Guide | The overview of this group |
| `architecture` | Guide | The overview of this group |
| `architecture/accessibility` | Here | Page changes are read out by `announcer.ts`. Lint rules for JSX do not read `.rsx`: the browser checks of the examples use axe instead |
| `architecture/fast-refresh` | Vite | `@vitejs/plugin-react`; for `.rsx`, the option `serve` |
| `architecture/nextjs-compiler` | Not for us | SWC. Here `.rsx` is compiled by `inertia-rsc-build`, and `.tsx` by Vite |
| `architecture/supported-browsers` | Vite | `build.target`. Tested each week in Chromium 112 and Firefox 113 |
| `community` | Not for us | About the Next.js project |
| `community/contribution-guide` | Not for us | About the Next.js project |
| `community/rspack` | Not for us | Another bundler for Next.js |
