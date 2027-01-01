# Coming from Next.js

What you know from the App Router, and what it is here. The [README](../README.md) has the
details.

| Next.js | Here |
|---|---|
| Server component, `.tsx` without a directive | A Rust function in an `.rsx` file, `fn Card(props: CardProps) -> Node` |
| `'use client'` | A `.tsx` file in `resources/js/components`. No directive, no import: `<SearchBox />` |
| Props that can be sent to a client component | What JSON can hold, elements, and actions. Not `Date`, `Map`, `Set`, `BigInt`, or whole numbers beyond 2^53. The Rust build checks them against the `.tsx` file |
| `async` server component | `async fn`, or `{load().await}` inside `<Suspense>` |
| `<Suspense fallback>` | The same, streamed as HTML on a first visit |
| `loading.tsx` | A `<Suspense>` around the content |
| `error.tsx` | `errorFallback` of `<Rsc>`, or `ErrorBoundary` in a client component. `retry` is `reset` |
| `error.digest` | The same. Rust logs the error with that id |
| `page.tsx`, `layout.tsx` | An Inertia page and Inertia's persistent layouts. A route's handler renders the content |
| `<Link href>` from `next/link` | `<Link href>`, without an import |
| `<Link>` fetches the shell of a page in view | `<Link prefetch="shell">`. Off unless you ask for it, and one for each address, not for each route |
| `<Link prefetch={true}>` | `<Link prefetch>`: the whole page, on hover |
| `useLinkStatus` | The same, from `inertia-rsc/navigation`. The link also has the attribute `data-loading` |
| `<Link onNavigate>`, `transitionTypes` | The same |
| `usePathname`, `useSearchParams`, `useParams`, `useSelectedLayoutSegment(s)` | The same, from `inertia-rsc/navigation` |
| `searchParams` of a page | A struct with `#[page_query("/films")]`, read with Laravel's `Query`. Its `href()` makes the links: [Filters in the address](../README.md#filters-in-the-address) |
| `<Link href={{ pathname, query }}>` | `Search { page: 2, ..search.clone() }.href()`, and `href('/films', { page: 2 })` from `inertia-rsc/navigation` in a client component. Both are checked |
| `@modal/(.)photos/[id]`: parallel and intercepting routes | `<Link into="modal">`, `<Slot name="modal">`, and `rsc.slot()` in the handler |
| Infinite scrolling, with an action that returns rows | `LongList<20>` in the handler and `<Link href={more} whenVisible>`. All rows come again, so an action changes any of them |
| `next/dynamic` | `inertia-rsc/dynamic` |
| `next/script` | `<Script strategy>`, without an import. `worker` is not there: it is experimental in Next.js |
| `@next/third-parties/google` | `inertia-rsc/third-parties`, with the same names. Nothing is loaded before the visitor agrees, unless `consent={false}` |
| `useReportWebVitals`, `useOffline` | `inertia-rsc/web-vitals`, `inertia-rsc/offline` |
| `webVitalsAttribution` | The same in `vite.config.ts`: `true`, for all five |
| `useServerInsertedHTML` | The same, from `inertia-rsc/navigation` |
| Route announcer | Built in |
| `export const instant = false`, and its warning | `rsc.instant(false).render(…)`. The warning is in the browser's console, for a wait of 50 ms or more |
| `npx next upgrade`, and its codemods | `npx inertia-rsc@latest upgrade` changes the versions, and tells what you must change by hand |
| `instant()` from `@next/playwright` | `instant()` from `inertia-rsc/playwright`, for visits. It also has `hydrated`, `streamed` and `barriers` |
| `loader` of `<Image>`, `images.loaderFile` | `loader` in a client component, `imageLoader` in `vite.config.ts` |
| `htmlLimitedBots` | `crawlers = ["googlebot"]` of `install!`: words, not a regular expression |
| `next/image`, `getImageProps` | `<Image>`, without an import, or from `inertia-rsc/image`. `images.remotePatterns` is `Images::new().allow(…)`. `import photo from './a.jpg'` is `picture("a.jpg")?` |
| `ImageResponse`, `opengraph-image.tsx` | `ImageResponse`, returned by a route. `style` is a text |
| `sitemap.ts`, `robots.ts`, `manifest.ts` | A route that returns a `Sitemap`, `RobotsTxt` or `WebManifest` |
| `page.mdx`, `mdx-components.tsx` | A `.mdx` file next to the `.rsx` files, and `mdx_components` in `build.rs` |
| `next/font` | `fonts` of `laravel-vite-plugin` |
| `style={{ color: 'red' }}` | `style="color: red"` on an element. For a client component: `style={style("color: red")}` |
| `<Form action="/search">` from `next/form` | The same, without an import |
| State kept with `<Activity>` (`cacheComponents`) | `keepPages: 3` in `vite.config.ts` |
| `scroll={false}` | `preserveScroll` |
| `'use server'` | `#[action]` on a Rust function. TypeScript functions are written from it |
| `<form action={save}>`, `useActionState`, `useFormStatus`, `bind` | The same |
| An action inside a component, that captures a variable | `#[action]` in the component, with `Sealed(id): Sealed<u32>` and `remove.bind(Sealed(id))`: encrypted as in Next.js, but passed by hand |
| `revalidatePath` | `revalidate_path("/films/1")` for stored pages. The page that an action was called on is refreshed anyway, unless it calls `cx.skip_refresh()` |
| `'use cache'` in a component or a function | `#[use_cache]` above it. Arguments are the key and `children` are passed through, as in Next.js |
| `cacheTag('films')` | `cache_tag("films")` |
| `cacheLife('hours')` | `cache_life(CacheLife::HOURS)`, or a time: `cache_life(10.minutes())`. The default expires after a day, not never. There is no `stale` time: that is for the browser, where `<Link cacheFor>` sets it |
| `cookies()` in `'use cache'` is an error | A `Session` as an argument, or `context::get` in the function, does not compile. A result with a text from `laravel::context` in it is not stored. This does not find everything: pass in what the result depends on |
| `'use cache'` on a page, static pages, partial prerendering | `#[stored_page]` on the handler. It is made as for a guest |
| `s-maxage` on a static page, for a CDN | `#[stored_page(cdn)]`. Off unless you ask for it. `inertia_rsc::on_expire` tells the CDN what has changed |
| `cookies()` makes a part dynamic | `connection().await` does, and it must be written: Rust cannot find it out |
| `export const revalidate = 60` | `cache_life(1.minute())` in the handler |
| `generateStaticParams` | `#[stored_page(paths = addresses)]`, and `store_pages` in a command |
| `output: 'export'` | `export_pages` in a command, for the pages of `#[stored_page]`. A visit gets `films/1.json`. With `basePath`: `export_pages_under` |
| `output: 'standalone'`, and the example of a container | `ssr: isSsrBuild ? { noExternal: true } : undefined` in `vite.config.ts`, as Laravel's starter app has it. See [Putting an app on a server](deploying.md) |
| `connection()`, `io()` | `connection().await`, whose result gives the session and headers |
| `draftMode()` | `draft_mode().await` |
| `'use cache: private'` | `#[use_cache(private)]`. It is kept on the server, by session, and not in the browser |
| `'use cache: remote'`, `cacheHandlers` | `#[use_cache(store = "redis")]` |
| `cacheLife` profiles in `next.config.js` | A `const` of `CacheLife::profile(…)` |
| `cache()` from React | `#[once_per_request]`, also with values of its own inside `#[use_cache]`. Not `#[laravel::once]`: that one keeps old data after an action |
| `<Chart stats={getStats()} />` and `use(stats)` | The same: pass the call without `.await`. It starts when the page is sent, because Rust's futures do nothing before |
| `updateTag('films')` | `update_tag("films").await?` |
| `revalidateTag('films', 'max')` | `revalidate_tag("films").await?` |
| `redirect('/x')` in an action | `return redirect("/x")`. Also `redirect(Redirect::intended(home, ()))`, for after a sign-in |
| A message after a redirect, by a cookie | `cx.flash("message", "Saved.")?`, in `usePage().flash` |
| `AGENTS.md` of `create-next-app` | `npx inertia-rsc init` adds a skill to `.agents/skills` |
| `cookies()`, `headers()` | Laravel's helpers and extractors |
| `useRouter()` | The same, from `inertia-rsc/navigation`. Or Inertia's `router` |
| `{...props}` | The same on HTML elements. On a server component it comes first |
| `notFound()` | `return Err(laravel::abort(404))` in an async component, or in the handler |
| `metadata`, `generateMetadata` | `<Head><title>…</title></Head>` in an `.rsx` file, also in an async component |
| `forbidden()`, `unauthorized()` | `laravel::abort(403)` and `laravel::abort(401)`, returned as an error. After the page was sent, `ErrorBoundary` gets the `status` |
| `catchError` | The same, from `inertia-rsc/error-boundary` |
| `onRequestError`, `register` | `on_request_error(…)`, and Laravel's `booted` |
| `taintObjectReference`, `taintUniqueValue` | The type `Tainted<T>`: sending it does not compile |
| `after(() => …)` | `after(async move { … }).await` |
| `dangerouslySetInnerHTML={{ __html: html }}` | `dangerouslySetInnerHTML={html}` |
| `useOptimistic` | The same |
| Fast Refresh | `serve: 'cargo run -- serve'` in `vite.config.ts`. A new tag, a changed text or a plain attribute is there in less than half a second. Rust code and components need a Rust build of some seconds. The limits are in [the README](../README.md#while-you-develop) |
| `error.tsx` overlay in development | The compiler's error, on the page |

## Where else to look

Laravel has routes and their files, route handlers, middleware, redirects, translations and sessions. Inertia has
layouts. Vite has fonts, CSS and environment variables. [nextjs-audit.md](nextjs-audit.md) lists each page of
Next.js's documentation for the App Router by its address, with where its feature is, also those that are missing here.

## Easily missed

- Markup is compiled into the Rust binary, so a change to an `.rsx` file needs a Rust build. Vite can do that for you, and while you develop it shows changed markup before the build.
- A component in a `<Suspense>` outlives the handler, so its props are owned or `'static`.
- One `<Rsc>` per prop: server content is always a top-level prop of an Inertia page.
