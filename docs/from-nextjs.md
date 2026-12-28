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
| `<Link prefetch>` | The same name, but on hover, and off unless you ask for it |
| `scroll={false}` | `preserveScroll` |
| `'use server'` | `#[action]` on a Rust function. TypeScript functions are written from it |
| `<form action={save}>`, `useActionState`, `useFormStatus`, `bind` | The same |
| `revalidatePath` after an action | Not needed: the page is refreshed, unless the action calls `cx.skip_refresh()` |
| `'use cache'` in a component or a function | `#[use_cache]` above it. Arguments are the key and `children` are passed through, as in Next.js. A whole page cannot be cached |
| `cacheTag('films')` | `cache_tag("films")` |
| `cacheLife('hours')` | `cache_life(CacheLife::HOURS)`, or a time: `cache_life(10.minutes())`. The default expires after a day, not never. There is no `stale` time: that is for the browser, where `<Link cacheFor>` sets it |
| `cookies()` in `'use cache'` is an error | A `Session` as an argument, or `context::get` in the function, does not compile. A result with a text from `laravel::context` in it is not stored. This does not find everything: pass in what the result depends on |
| `cache()` from React | `#[once_per_request]`, also with values of its own inside `#[use_cache]`. Not `#[laravel::once]`: that one keeps old data after an action |
| `<Chart stats={getStats()} />` and `use(stats)` | The same: pass the call without `.await`. It starts when the page is sent, because Rust's futures do nothing before |
| `updateTag('films')` | `update_tag("films").await?` |
| `revalidateTag('films', 'max')` | `revalidate_tag("films").await?` |
| `redirect('/x')` in an action | `return redirect("/x")` |
| `cookies()`, `headers()` | Laravel's helpers and extractors |
| `useRouter()`, `router.refresh()` | Inertia's `router`, `router.reload()` |
| `{...props}` | The same on HTML elements. On a server component it comes first |
| `notFound()` | `return Err(laravel::abort(404))` in an async component, or in the handler |
| `<title>` or `metadata` | Inertia's `<Head>` in the page |

## Not here

- `'use cache'` on a whole page, static generation, partial prerendering. An Inertia page has
  parts of one visitor in it; cache the components on it.
- File conventions for routes: routes are Laravel's.
- Actions written inside a component that capture its variables. Pass them with `bind`.

## Easily missed

- Markup is compiled into the Rust binary, so a change to an `.rsx` file needs a Rust build.
- A component in a `<Suspense>` outlives the handler, so its props are owned or `'static`.
- One `<Rsc>` per prop: server content is always a top-level prop of an Inertia page.
