// Pages fetched in advance, only as far as they are ready at once. They are shown for the
// moment that the page itself takes to arrive.

import { http, router } from '@inertiajs/react';

import { extendClient } from './http.js';

export type Shell = { component: string; props: Record<string, never> };
type Page = Shell & { url: string };

/** As long as Next.js keeps them. */
const KEEP = 5 * 60_000;
/** A page can have many links. */
const AT_ONCE = 4;

const shells = new Map<string, Shell>();
const listeners = new Set<() => void>();
type Job = { url: string; version: string | null };
let waiting: Job[] = [];
const running = new Set<string>();
/** Changes when everything fetched so far is out of date. */
let round = 0;
let visits = false;

const changed = () => listeners.forEach((listener) => listener());
/** `useSyncExternalStore` calls it. */
export function onShells(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** The path and query of `href`, which are also what a page says its address is. */
function pageUrl(href: string): string {
  const { pathname, search } = new URL(href, location.href);
  return pathname + search;
}

export const shellOf = (href: string): Shell | undefined => shells.get(pageUrl(href));

/** Is the page itself on its way, after its shell was shown? */
export const isVisiting = (): boolean => visits;
export function visiting(now: boolean): void {
  visits = now;
  changed();
}

/** What they show may have changed, for example who is signed in. */
export function forgetShells(): void {
  round++;
  shells.clear();
  changed();
}

let listening = false;
function listen(): void {
  if (listening) return;
  listening = true;
  router.on('finish', ({ detail: { visit } }: { detail: { visit: { method: string } } }) => {
    if (visit.method !== 'get') forgetShells();
  });
}

/** Fetch it soon. Returns how to give up, which only helps while it waits for its turn. */
export function fetchShell(href: string, version: string | null): () => void {
  listen();
  const url = pageUrl(href);
  const saves = (navigator as { connection?: { saveData?: boolean } }).connection?.saveData;
  if (saves || url === pageUrl(location.href) || shells.has(url) || running.has(url)) return () => {};
  const job = { url, version };
  if (!waiting.some((other) => other.url === url)) waiting.push(job);
  next();
  return () => void (waiting = waiting.filter((other) => other !== job));
}

function next(): void {
  while (running.size < AT_ONCE && waiting.length > 0) {
    const job = waiting.shift()!;
    running.add(job.url);
    // Without a shell the link still works, so a failure is not reported.
    void load(job)
      .catch(() => {})
      .finally(() => {
        running.delete(job.url);
        next();
      });
  }
}

async function load({ url, version }: Job): Promise<void> {
  extendClient();
  const started = round;
  const client = http.getClient() as unknown as { request: (config: object) => Promise<{ data: string; headers: Record<string, string> }> };
  const { data, headers } = await client.request({
    method: 'get',
    url: location.origin + url,
    headers: {
      Accept: 'text/html, application/xhtml+xml',
      'X-Inertia': true,
      'X-Rsc-Shell': '1',
      Purpose: 'prefetch',
      ...(version !== null && { 'X-Inertia-Version': version }),
    },
  });
  if (!headers['x-inertia']) return;
  const page = JSON.parse(data) as Page;
  // Another address: a redirect, for example to the login page.
  if (page.url !== url || started !== round) return;
  const shell = { component: page.component, props: page.props };
  // The code of the page as well.
  await (router as unknown as { resolveComponent?: (name: string, page: Page) => Promise<unknown> }).resolveComponent?.(page.component, page);
  if (started !== round) return;
  shells.set(url, shell);
  changed();
  setTimeout(() => {
    if (shells.get(url) !== shell) return;
    shells.delete(url);
    changed();
  }, KEEP);
}
