# Every Next.js feature, checked

Made on 2026-12-28 from the list of App Router pages in <https://nextjs.org/docs/llms.txt> (310
pages). Each feature is in one of four groups. Nothing is left to build.

## Built in 1.5 to 1.7

| # | Next.js | Here | Version | Done |
|---|---|---|---|---|
| 1 | `usePathname`, `useSearchParams`, `useParams`, `useRouter`, `useSelectedLayoutSegment(s)` | The same hooks, from `inertia-rsc/navigation`, on top of Inertia's router | 1.5 | Yes |
| 2 | `useLinkStatus` | The same, inside the built-in `<Link>` | 1.5 | Yes |
| 3 | `<Link onNavigate>`, `transitionTypes`, view transitions | On the built-in `<Link>` | 1.5 | Yes |
| 4 | `catchError` | The same, from `inertia-rsc/error-boundary` | 1.5 | Yes |
| 5 | `not-found`, `forbidden`, `unauthorized` inside a page that is already streaming | The status reaches the error boundary; the page gets `noindex` | 1.5 | Yes |
| 6 | `next/dynamic`, `ssr: false` | `dynamic` from `inertia-rsc/dynamic` | 1.5 | Yes |
| 7 | `next/script` | Built-in `<Script strategy>` | 1.5 | Yes |
| 8 | `useReportWebVitals` | The same, from `inertia-rsc/web-vitals` | 1.5 | Yes |
| 9 | `useOffline`, retry when the connection is back | The same, from `inertia-rsc/offline` | 1.5 | Yes |
| 10 | Parallel and intercepting routes: a link that opens in a modal, with an address of its own | `<Link into="modal">` and `<Slot name="modal">` | 1.5 | Yes |
| 11 | `next/image`, the image optimizer | Built-in `<Image>`, and a route that resizes | 1.6 | Yes |
| 12 | `ImageResponse`, `opengraph-image` | `ImageResponse` from Rust markup, without a browser | 1.6 | Yes |
| 13 | `sitemap`, `generateSitemaps`, `robots`, `manifest` | Rust types that a route returns | 1.6 | Yes |
| 14 | MDX | `.mdx` files next to `.rsx` files | 1.6 | Yes |
| 15 | Static generation, `generateStaticParams`, ISR, partial prerendering | A route that is marked as the same for everyone: its page is stored and its slow parts still stream | 1.7 | Yes |
| 16 | `connection()`, `io()` | `connection().await` keeps a part out of what is stored | 1.7 | Yes |
| 17 | Draft mode | `draft_mode()`; cached functions and stored pages are then passed by | 1.7 | Yes |
| 18 | `'use cache: private'`, `'use cache: remote'`, `cacheHandlers`, own `cacheLife` profiles | Options of `#[use_cache]` | 1.7 | Yes |
| 19 | Actions written inside a component that capture its variables, encrypted | `#[action]` in a component, with `Sealed` arguments that are encrypted | 1.7 | Yes |
| 20 | `onRequestError`, `register` | A hook with the error and where it happened | 1.7 | Yes |
| 21 | `revalidatePath` | For stored pages | 1.7 | Yes |
| 22 | `taint` | A wrapper that cannot be sent to the browser | 1.7 | Yes |

## Built before (1.0 to 1.4)

Server and client components, streaming, server actions, `use cache`, `cacheTag`, `cacheLife`,
`updateTag`, `revalidateTag`, `cache`, `use(promise)`, `<Link>`, prefetched shells, `<Form>`, `<Activity>`,
metadata, `after`, `refresh`, error boundaries, Fast Refresh. See [from-nextjs.md](from-nextjs.md).

## Laravel, Inertia or Vite already does it

| Next.js | There |
|---|---|
| Routes, dynamic segments, groups, route handlers, `proxy`, redirects, rewrites, headers, `basePath`, `trailingSlash` | Laravel's router and middleware |
| `layout`, `template`, `default` | Inertia's persistent layouts. A `key` on a layout makes it a template |
| `cookies`, `headers`, `NextRequest`, `NextResponse`, `userAgent`, authentication, sessions, translations, tenants, background jobs, CSP | Laravel |
| `typedRoutes` | Wayfinder for Laravel Rust |
| `next/font` | `fonts` of `laravel-vite-plugin`: files on your own server, and fallbacks of the same size |
| CSS, Sass, Tailwind, CSS-in-JS, environment variables, source maps, `transpilePackages`, `optimizePackageImports`, React Compiler | Vite and its plugins |
| `public` folder, icons, `assetPrefix`, `compress`, `generateEtags` | Laravel and the web server |
| JSON-LD | `<script type="application/ld+json" dangerouslySetInnerHTML={json}>` |

## Not a feature of a library like this

Turbopack, webpack, SWC and codemod options, adapters, the edge runtime, `create-next-app`, the
Next.js CLI, DevTools and MCP server, AI agent files, options for hosting on Vercel, static
export of an app that needs its server.
