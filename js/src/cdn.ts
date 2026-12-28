// A CDN may keep the pages of `#[stored_page(cdn)]`. The same address gives a document to a
// browser and JSON to a visit, and many CDNs do not look at `Vary`, which says so. Visits then
// have an address of their own, as in Next.js: the server takes `_rsc` off again.

type Config = { method: string; url: string; headers?: Record<string, unknown> };
type Answer = { headers: Record<string, string> };

/** Does this app have such pages? */
let inUse = false;
let personal = 0;

/** Any server content says so. */
export function seen(content: { cdn?: boolean }): void {
  inUse ||= content.cdn === true;
}

/** With one of these headers, the answer is not the page that everyone gets. */
const NOT_THE_PAGE = ['x-inertia-partial-component', 'x-rsc-own', 'x-rsc-slot', 'x-rsc-stream'];

export function addressed<C extends Config>(config: C): C {
  const { method, url, headers = {} } = config;
  if (!inUse || method.toLowerCase() !== 'get' || !('X-Inertia' in headers)) return config;
  const address = new URL(url, location.href);
  const names = Object.keys(headers).map((name) => name.toLowerCase());
  const shared = !names.some((name) => NOT_THE_PAGE.includes(name));
  const value = shared ? String(headers['X-Inertia-Version'] ?? '') : `own-${Date.now()}-${++personal}`;
  address.search += `${address.search ? '&' : '?'}_rsc=${encodeURIComponent(value)}`;
  return { ...config, url: address.href };
}

/**
 * Sends a visit. On a page without server content nobody knows about the CDN yet, which may then
 * give the document: that one is asked for again.
 */
export async function throughCdn<C extends Config, A extends Answer>(config: C, send: (config: C) => Promise<A>): Promise<A> {
  const sent = addressed(config);
  const answer = await send(sent);
  if (sent !== config || inUse || !('X-Inertia' in (config.headers ?? {})) || answer.headers['x-inertia'] || !answer.headers['x-rsc-stored']) return answer;
  inUse = true;
  return send(addressed(config));
}

/** The browser must not keep the page as the CDN does: it would show it after a change. */
export const isAddressed = (url: string): boolean => inUse && /[?&]_rsc=/.test(url);
