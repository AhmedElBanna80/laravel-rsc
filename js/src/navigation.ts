// `next/navigation`, on top of Inertia's router. Client components import it, so it
// must not import the rest of this package before it is needed.

import { router, usePage } from '@inertiajs/react';
import { useMemo } from 'react';

import { transition } from './transition.js';

export { useLinkStatus } from './link-status.js';
export { useServerInsertedHTML } from './server-inserted.js';

/** Filled by `check_links!` in Rust, in `resources/js/server/app-routes.d.ts`. */
export interface Addresses {}

type Path = Addresses extends { path: infer P extends string } ? P : string;

/**
 * Where a link may lead: a page of this app, with a query or a place on it, or another site. Any text, as long as the
 * app has no `app-routes.d.ts`. For one that you compute: `address as Address`.
 */
export type Address =
  | Path
  | `${Path}?${string}`
  | `${Path}#${string}`
  | `?${string}`
  | `#${string}`
  | `${'http' | 'https'}://${string}`
  | `${'mailto' | 'tel'}:${string}`;

type Queries = Addresses extends { queries: infer Q } ? Q : Record<string, Record<string, unknown>>;
/** `film` of `/films/{film}` and of `/films/{film:slug}`. */
type Names<Route> = Route extends `${string}{${infer Name}}${infer Rest}` ? (Name extends `${infer Own}:${string}` ? Own : Name) | Names<Rest> : never;
type Parameters<Route> = string extends Route
  ? [parameters?: Record<string, string | number>]
  : [Names<Route>] extends [never]
    ? []
    : [parameters: Record<Names<Route>, string | number>];

/**
 * The address of a page with a query, which Rust reads with `#[page_query]`:
 * `href('/films/{film}', { page: 2 }, { film: 7 })` is `/films/7?page=2`.
 *
 * What is `undefined`, `null` or an empty text is left out, as Laravel reads it as the default. A default itself is not:
 * only Rust knows it.
 */
export function href<Route extends keyof Queries & string>(route: Route, query: Partial<Queries[NoInfer<Route>]>, ...[parameters]: Parameters<NoInfer<Route>>): Address {
  const values = (parameters ?? {}) as Record<string, string | number>;
  const path = route.replace(/\{([^}:]+)[^}]*\}/g, (_, name: string) => {
    if (values[name] === undefined) throw new Error(`\`href\` has no \`${name}\` for ${route}.`);
    return encodeURIComponent(values[name]);
  });
  const params = new URLSearchParams();
  for (const [name, value] of Object.entries(query)) {
    const [key, items] = Array.isArray(value) ? [`${name}[]`, value as unknown[]] : [name, [value]];
    for (const item of items) if (item !== undefined && item !== null && item !== '') params.append(key, String(item));
  }
  const text = params.toString(); // `size` is newer than some browsers.
  return (text ? `${path}?${text}` : path) as Address;
}

const address = (url: string) => new URL(url, 'http://localhost');
/** Any address will do: only the path and the query are read. */
const useUrl = (): string => usePage().url;

/** The path of the page, such as `/films/7`. */
export function usePathname(): string {
  const url = useUrl();
  return useMemo(() => address(url).pathname, [url]);
}

/** The query of the page. It cannot be changed: visit another address for that. */
export function useSearchParams(): ReadonlyURLSearchParams {
  const { search } = address(useUrl());
  return useMemo(() => new ReadonlyURLSearchParams(search), [search]);
}

export class ReadonlyURLSearchParams extends URLSearchParams {
  override append(): never {
    return refuse();
  }
  override delete(): never {
    return refuse();
  }
  override set(): never {
    return refuse();
  }
  override sort(): never {
    return refuse();
  }
}
function refuse(): never {
  throw new Error('The query of the page cannot be changed here. Copy it with `new URLSearchParams(params)`, and visit the new address.');
}

/**
 * The parts of the address that the route names: `{ film: '7' }` for `/films/{film}`. Rust
 * sends them with server content, so on a page without any there are none.
 */
export function useParams<Params extends Record<string, string> = Record<string, string>>(): Params {
  const { props } = usePage();
  for (const value of Object.values(props)) {
    if (typeof value === 'object' && value !== null && '$rsc' in value && 'params' in value) return value.params as Params;
  }
  return {} as Params;
}

/**
 * The parts of the path after `base`, the address of the layout that asks:
 * `useSelectedLayoutSegments('/films')` is `['7', 'reviews']` on `/films/7/reviews`.
 */
export function useSelectedLayoutSegments(base = '/'): string[] {
  const path = usePathname();
  return useMemo(() => {
    const start = base.replace(/\/+$/, '');
    if (path !== start && !path.startsWith(`${start}/`)) return [];
    return path.slice(start.length).split('/').filter(Boolean).map(decoded);
  }, [path, base]);
}
function decoded(part: string): string {
  try {
    return decodeURIComponent(part);
  } catch {
    return part; // `%` can be on its own in an address.
  }
}

/** The first of them, or `null`. */
export const useSelectedLayoutSegment = (base = '/'): string | null => useSelectedLayoutSegments(base)[0] ?? null;

export type NavigateOptions = {
  /** `false`: stay where the page is scrolled to. */
  scroll?: boolean;
  /** Animate the change, with these types for `:active-view-transition-type(...)` in CSS. */
  transitionTypes?: string[];
};
export type AppRouter = {
  push: (href: Address, options?: NavigateOptions) => void;
  replace: (href: Address, options?: NavigateOptions) => void;
  /** Ask the server for the page again. What is on it keeps its state. */
  refresh: () => void;
  /** Fetch a page before it is needed: all of it, or what is ready at once (`'shell'`). */
  prefetch: (href: Address, options?: { kind?: 'full' | 'shell' }) => void;
  back: () => void;
  forward: () => void;
};

function visit(href: string, replace: boolean, { scroll = true, transitionTypes }: NavigateOptions = {}): void {
  const url = new URL(href, location.href);
  if (!/^https?:$/.test(url.protocol)) throw new Error(`The router cannot go to ${url.protocol} addresses.`);
  // Inertia is for the pages of this app.
  if (url.origin !== location.origin) return replace ? location.replace(url) : location.assign(url);
  router.visit(url, { replace, preserveScroll: !scroll, ...transition(transitionTypes) });
}

const appRouter: AppRouter = {
  push: (href, options) => visit(href, false, options),
  replace: (href, options) => visit(href, true, options),
  refresh: () => router.reload(),
  prefetch: (href, { kind = 'full' } = {}) => {
    if (kind === 'full') return router.prefetch(href, {}, { cacheFor: '5m' });
    void import('./shells.js').then(({ fetchShell, renewShell }) => (renewShell(href), fetchShell(href, null)));
  },
  back: () => history.back(),
  forward: () => history.forward(),
};

/** Always the same object. Inertia's own `router` can do more. */
export const useRouter = (): AppRouter => appRouter;
