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
/** The visit whose shell is on screen. */
let visit: { id: unknown } | undefined;
/** Links to these stay in view. Fetching again and again would keep the server busy. */
const expired = new Set<string>();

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
export const isVisiting = (): boolean => visit !== undefined;

type Visit = { id: unknown };
/** Inertia calls it before it shows the shell, and also when the app then stops the visit. */
export function visitStarts({ id }: Visit): void {
  visit = { id };
  changed();
  let running = false;
  const remove = router.on('start', ({ detail }: { detail: { visit: Visit } }) => void (running ||= detail.visit.id === id));
  setTimeout(() => {
    remove();
    if (!running) visitEnds({ id });
  }, 3_000);
}
/** Of an earlier one too, which the next one has stopped. */
export function visitEnds({ id }: Visit): void {
  if (visit?.id !== id) return;
  visit = undefined;
  changed();
}

/** For Rust: not the stored page, which is the same for everyone. */
export const OWN = { 'X-Rsc-Own': '1' };
/** Content whose rest has been asked for: React's strict mode asks twice. The next visit has another object. */
const asked = new WeakSet<object>();

/** A stored page is on screen. The one of this visitor has the parts that it leaves open. */
export function askForOwnPage(content: object): void {
  if (asked.has(content)) return;
  asked.add(content);
  router.reload({ headers: OWN, showProgress: false } as Parameters<typeof router.reload>[0]);
}

/** Does the shell come from a stored page with something left open? Asking for the page would give it again. */
export const isStored = ({ props }: Shell): boolean =>
  Object.values(props as Record<string, { stored?: boolean; open?: number } | null>).some((value) => value?.stored === true && value.open !== undefined);

/** What they show may have changed, for example who is signed in. */
export function forgetShells(): void {
  round++;
  shells.clear();
  expired.clear();
  changed();
}

/** The link has left the view, or the pointer is on it: from here on it may be fetched again. */
export const renewShell = (href: string): void => void expired.delete(pageUrl(href));

/** Fetch it soon. Returns how to give up, which only helps while it waits for its turn. */
export function fetchShell(href: string, version: string | null): () => void {
  const url = pageUrl(href);
  const saves = (navigator as { connection?: { saveData?: boolean } }).connection?.saveData;
  if (saves || url === pageUrl(location.href) || shells.has(url) || running.has(url) || expired.has(url)) return () => {};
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

async function load(job: Job): Promise<void> {
  const { url, version } = job;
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
  if (page.url !== url) return;
  const shell = { component: page.component, props: page.props };
  // The code of the page as well.
  await (router as unknown as { resolveComponent?: (name: string, page: Page) => Promise<unknown> }).resolveComponent?.(page.component, page);
  if (started !== round) return void waiting.push(job); // From before a change.
  shells.set(url, shell);
  changed();
  setTimeout(() => {
    if (shells.get(url) !== shell) return;
    shells.delete(url);
    expired.add(url);
    changed();
  }, KEEP);
}
