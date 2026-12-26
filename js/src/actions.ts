// Calling a Rust function from the browser.

import { router } from '@inertiajs/react';

import { slowPartsArrived } from './decoder.js';

/** Why a call to a server action failed. */
export class ActionError extends Error {
  override readonly name = 'ActionError';
  constructor(
    message: string,
    /** The HTTP status of the answer. */
    readonly status: number,
    /** Messages by field, when Laravel's validation refused the input. */
    readonly errors: Record<string, string[]> | undefined,
  ) {
    super(message);
  }
}

/**
 * A Rust function marked `#[action]`, as a function to call or to give to a form.
 * The files in `resources/js/server` use this. Import from those.
 */
export function serverAction<Action extends (...args: never[]) => Promise<unknown>>(id: string): Action {
  return ((...args: unknown[]) => callServer(id, args)) as unknown as Action;
}

/** The last call that was made. Calls run one at a time, in order, as in Next.js. */
let last: Promise<unknown> = Promise.resolve();

/** React calls this for each use of a server action. */
export async function callServer(id: string, args: unknown[]): Promise<unknown> {
  // Now, not when its turn comes: the form may have changed by then.
  const body = JSON.stringify({ id, args: args.map(encode) });
  const call = last.then(() => run(body));
  last = call.catch(() => {});
  const { result, slowParts } = await call;
  // The next call need not wait for these.
  await slowParts;
  return result;
}

/** The answer, once the page is up to date except for its slow parts. */
type Answer = { result?: unknown; slowParts?: Promise<void> | undefined };

async function run(body: string): Promise<Answer> {
  const token = /(?:^|; )XSRF-TOKEN=([^;]*)/.exec(document.cookie)?.[1];
  const response = await fetch('/_rsc/action', {
    method: 'POST',
    headers: {
      // Not JSON: Laravel would take the call itself for the submitted form.
      'Content-Type': 'application/x-rsc-action',
      Accept: 'application/json',
      ...(token && { 'X-XSRF-TOKEN': decodeURIComponent(token) }),
    },
    body,
  });
  const answer = (await response.json().catch(() => null)) ?? {};
  if (!response.ok) {
    throw new ActionError(answer.message || `The server action failed (status ${response.status}).`, response.status, answer.errors);
  }
  // Pages that were fetched before may show what the action has changed.
  router.flushAll();
  if (typeof answer.redirect === 'string') return follow(new URL(answer.redirect, location.href));
  if (response.redirected || !('result' in answer)) {
    // For example a middleware that sends visitors to a login page.
    throw new ActionError(`The server action was not answered by inertia-rsc, but by ${response.url}.`, response.status, undefined);
  }
  const { slowParts, ignored } = await visited((options) => router.reload(options));
  // Inertia ignores the answer to a reload when the app has a new version.
  if (ignored) location.reload();
  return { result: answer.result, slowParts };
}

async function follow(url: URL): Promise<Answer> {
  if (!/^https?:$/.test(url.protocol)) throw new Error(`A server action cannot redirect to ${url.protocol} addresses.`);
  if (url.origin !== location.origin) {
    location.assign(url);
    // The browser leaves this page. If the visitor comes back and the browser
    // had kept it as it was, load it again. Later calls do not wait for this one.
    addEventListener('pageshow', (event) => event.persisted && location.reload());
    return { slowParts: new Promise(() => {}) };
  }
  // A redirect starts the page anew, also when it leads to the same one: nothing
  // is left that waits for a value the action did not return.
  const same = url.pathname === location.pathname;
  const { slowParts } = await visited((options) => router.visit(url, { preserveScroll: same, ...options }), same);
  return { slowParts };
}

type Page = { props: Record<string, unknown>; version: string | null };
type Options = NonNullable<Parameters<typeof router.reload>[0]>;

/**
 * Wait for an Inertia visit, whatever becomes of it. `slowParts` only for a page
 * that stays: React holds back other transitions while an action is pending, so
 * waiting would keep the slow parts of a new page from appearing one by one.
 */
function visited(visit: (options: Options) => void, stays = true): Promise<{ slowParts?: Promise<void>; ignored?: boolean }> {
  return new Promise((resolve) => {
    let running = 0; // More than one when Inertia follows a redirect.
    let settled = false;
    let page: Page | undefined;
    let slowParts: Promise<void> | undefined;
    const settle = () => void (settled = true);
    const arrived = (page: Page | undefined) => {
      settled = true;
      if (page && stays) slowParts = slowPartsArrived(page.props, page.version);
    };
    visit({
      onCancelToken: () => void running++,
      onBeforeUpdate: (next: Page) => void (page = next),
      onSuccess: (page: Page) => arrived(page),
      onError: () => arrived(page), // The page has validation messages. It has arrived all the same.
      onCancel: settle,
      onHttpException: settle,
      onNetworkError: settle,
      onFinish: () => {
        if (--running === 0) resolve({ ...(slowParts && { slowParts }), ignored: !settled });
      },
    });
    // The app stopped it, in a listener of Inertia's `before` event.
    if (running === 0) resolve({});
  });
}

const isExact = (value: unknown) => Number.isSafeInteger(value) || (Number.isFinite(value) && !Number.isInteger(value));

/** What JSON would change without a word is an error here. */
function encode(value: unknown): unknown {
  if (value === undefined || value === null) return null;
  if (typeof value === 'string' || typeof value === 'boolean' || isExact(value)) return value;
  if (typeof value === 'object') {
    if (value instanceof FormData) {
      const fields = [...value];
      if (fields.some(([, field]) => typeof field !== 'string')) {
        throw new Error('A server action cannot receive files yet. Upload them with an Inertia form.');
      }
      return { $form: fields };
    }
    if (value instanceof Date) return value.toISOString();
    if (Array.isArray(value)) return value.map(encode);
    const prototype = Object.getPrototypeOf(value);
    if (prototype === Object.prototype || prototype === null) {
      const fields = Object.entries(value).filter(([, field]) => field !== undefined);
      return Object.fromEntries(fields.map(([name, field]) => [name, encode(field)]));
    }
  }
  const kind = typeof value === 'object' ? value.constructor?.name : typeof value === 'number' ? String(value) : typeof value;
  throw new Error(`A server action cannot receive this value: ${kind}. Pass plain objects, arrays, texts, numbers, dates or a FormData.`);
}
