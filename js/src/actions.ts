// Calling a Rust function from the browser.

import { router, socketId } from '@inertiajs/react';

import { ActionError, connect } from './action.js';
import { ARGS, encode, query } from './arguments.js';
import { slowPartsArrived, slowPartsFrom } from './decoder.js';
import { answering } from './http.js';
import { whenOnline } from './offline.js';
import { acting, changedByAction, changesByActions, pageOf } from './long-list.js';
import { nextOnScreen } from './on-screen.js';
import { forgetPages } from './pages.js';
import { parseId } from './registry.js';
import { readLines } from './rows.js';
import { forgetShells } from './shells.js';
import { open } from './slot-state.js';

/** The last call that was made. Calls run one at a time, in order, as in Next.js. */
let last: Promise<unknown> = Promise.resolve();

/** React calls this for each use of a server action. */
export async function callServer(text: string, args: unknown[]): Promise<unknown> {
  // Now, not when its turn comes: the form may have changed by then.
  const { id, bound } = parseId(text);
  const all = [...bound, ...args];
  const body = bodyOf(all);
  const call = acting(last.then(() => run(id, body, all)));
  last = call.catch(() => {});
  const { result, slowParts } = await call;
  // The next call need not wait for these.
  await slowParts;
  return result;
}

connect(callServer);

let version: string | null = null;
/** The version of the app's assets, for Inertia's check that they are up to date. */
export const setVersion = (current: string | null): void => void (version = current);

/** JSON, or, for a form, its own fields and files with the arguments next to them. */
function bodyOf(args: unknown[]): string | FormData {
  let form: FormData | undefined;
  const encoded = encode(args, (found) => {
    if (form !== undefined) throw new Error('A server action can receive one FormData, not two.');
    form = found;
    return { $form: 0 };
  });
  const json = JSON.stringify(encoded);
  if (form === undefined) return json;
  const body = new FormData();
  body.append(ARGS, json);
  for (const [name, value] of form) if (!name.startsWith('$')) body.append(name, value);
  return body;
}

/** The answer, once the page is up to date except for its slow parts. */
type Answer = { result?: unknown; slowParts?: Promise<void> | undefined };
type Head = { result?: unknown; redirect?: string; state?: number; page?: boolean; content?: string };

/** How often something had been changed when each address was last fetched. */
const fetched = new Map<string, number>();

/**
 * From here on, going back to a page brings its new version too. Inertia shows a page as
 * the browser's history has it, from before the change.
 */
function outdated(): void {
  if (changedByAction() > 1) return;
  router.on('navigate', ({ detail: { page, type } }: { detail: { page: { url: string }; type?: string } }) => {
    const now = changesByActions();
    const isNew = () => void fetched.set(page.url, now);
    if (type !== 'history') isNew();
    // Only when it has arrived: the visitor may be gone before that.
    else if ((fetched.get(page.url) ?? 0) < now) router.reload({ onSuccess: isNew });
  });
}

const here = () => location.pathname + location.search;

async function run(id: string, body: string | FormData, args: unknown[]): Promise<Answer> {
  const token = /(?:^|; )XSRF-TOKEN=([^;]*)/.exec(document.cookie)?.[1];
  const page = here();
  const abort = new AbortController();
  const response = await whenOnline(() =>
    fetch(`${location.origin}${page}${location.search ? '&' : '?'}${query(id)}`, {
      method: 'POST',
    headers: {
      'X-Rsc-Action': '1',
      Accept: 'application/json',
      // Not JSON: Laravel would take the arguments for the request's input.
      ...(typeof body === 'string' && { 'Content-Type': 'application/x-rsc-action' }),
      ...(version !== null && { 'X-Inertia-Version': version }),
      // For `broadcast::event(…).to_others()`: this page is brought up to date anyway.
      ...(socketId.resolve() && { 'X-Socket-Id': socketId.resolve()! }),
      ...(token && { 'X-XSRF-TOKEN': decodeURIComponent(token) }),
    },
    body,
    signal: abort.signal,
  }),
    abort.signal,
  );
  if (!response.ok) {
    const { message, errors } = (await response.json().catch(() => null)) ?? {};
    if (response.status === 401 && (await asksToSignIn(page))) {
      // The form can still be there, in a layout around the sign-in page too. This answer need not be from this package, so it
      // does not say where the state is. React sends it before what the form has.
      return { result: args.at(-1) instanceof FormData ? args.at(-2) : undefined };
    }
    throw new ActionError(message || `The server action failed (status ${response.status}).`, response.status, errors);
  }
  if (!response.headers.has('X-Rsc-Action') || !response.body) {
    // For example a middleware that sends visitors to a login page.
    throw new ActionError(`The server action was not answered by inertia-rsc, but by ${response.url}.`, response.status, undefined);
  }
  const lines = readLines(response.body);
  const next = async () => (await lines.next()).value ?? '';
  const head = JSON.parse(await next()) as Head;
  if (head.redirect === undefined && head.page === undefined) return { result: head.result };

  // Pages that were fetched before may show what the action has changed.
  router.flushAll();
  forgetShells();
  outdated();
  if (head.redirect !== undefined) {
    const answer = await follow(new URL(head.redirect, location.href));
    // The form can still be there: the app stopped the visit, it was a download, or the form is in a layout. The state
    // that it had is better than none, which a form that reads `state.errors` cannot be drawn with.
    return { ...answer, ...(head.state !== undefined && { result: args[head.state] }) };
  }
  const made = head.page ? await next() : undefined;
  let headers: Record<string, string> | undefined;
  let said: Record<string, unknown> | undefined;
  if (made === undefined || here() !== page || open.current) {
    // The visitor is on another page by now, or the server made none. Or this is a page that is
    // open inside another one: then both are asked for.
    abort.abort();
    // The server gives a message once, and it was in this page.
    const { flash = {} } = made ? (JSON.parse(made) as { flash?: Record<string, unknown> }) : {};
    if (Object.keys(flash).length > 0) said = flash;
  } else {
    headers = answering(made);
    if (head.content !== undefined) slowPartsFrom(lines, head.content, abort);
  }
  const left = pageOf(here());
  const onCancel = (options: Options) => () => {
    options.onCancel!(undefined as never);
    // The visitor leaves: the next page has it.
    if (said) sayOnNextPage(said, left);
    said = undefined;
  };
  const { slowParts, ignored } = await visited((options) => router.reload({ ...options, ...(headers ? { headers } : { onCancel: onCancel(options) }) }));
  // Inertia ignores the answer to a reload when the app has a new version.
  if (ignored) location.reload(); // A message is lost here.
  else if (said) router.flash(said);
  return { result: head.result, slowParts };
}

/** `left`: the page that it was said on. */
function sayOnNextPage(flash: Record<string, unknown>, left: string): void {
  let isSaid = false;
  const say = () => {
    if (isSaid) return;
    isSaid = true;
    stops.forEach((stop) => stop());
    // Inertia is not done with the new page yet, and would report the message a second time.
    setTimeout(() => router.flash(flash));
  };
  const stops = [
    // Going back: `outdated` asks for that page again, and a message from before that would be gone.
    router.on('navigate', ({ detail: { type } }: { detail: { type?: string } }) => void (type !== 'history' && say())),
    // `navigate` is not for a visit that replaces the address, and `success` also for props of the page that is left.
    router.on('success', () => void (pageOf(here()) !== left && say())),
  ];
}

/**
 * The session has ended, or was ended in another tab. The page itself knows where to sign in, and Laravel then leads
 * back to it. One that is for everyone just stays, and the action has failed.
 */
async function asksToSignIn(page: string): Promise<boolean> {
  if (here() !== page) return false;
  router.flushAll();
  forgetShells();
  const stays = (next: { url: string }) => next.url === page;
  const { shown } = await visited((options) => router.visit(page, { ...options, replace: true, preserveScroll: true, preserveState: stays }), false);
  if (here() === page) return false;
  await shown?.();
  forgetPages();
  return true;
}

async function follow(url: URL): Promise<Answer> {
  if (!/^https?:$/.test(url.protocol)) throw new Error(`A server action cannot redirect to ${url.protocol} addresses.`);
  if (url.origin !== location.origin) return leaveFor(url);
  // A redirect starts the page anew, also when it leads to the same one: nothing
  // is left that waits for a value the action did not return.
  const same = url.pathname === location.pathname;
  const { slowParts, shown, failed } = await visited((options) => router.visit(url, { preserveScroll: same, ...options }), same, true);
  // As in Next.js: the browser itself shows what is there, if only an error. The action has done its work.
  if (failed === 'download') {
    location.assign(url); // This page stays.
    return {};
  }
  if (failed) return leaveFor(url);
  // Before that, React would draw the form that the visitor leaves once more, as if nothing had happened.
  await shown?.();
  forgetPages(); // The action may have signed someone in or out.
  return { slowParts };
}

function leaveFor(url: URL): Answer {
  const onlyScrolls = url.hash !== '' && url.href.replace(/#.*/, '') === location.href.replace(/#.*/, '');
  location.assign(url);
  if (onlyScrolls) location.reload();
  // If the visitor comes back and the browser had kept this page as it was, load it again. Later calls do not wait for
  // this one.
  addEventListener('pageshow', (event) => event.persisted && location.reload());
  return { slowParts: new Promise(() => {}) };
}

type Page = { props: Record<string, unknown>; version: string | null };
/** What the browser has to load itself. */
type Failure = 'page' | 'download' | undefined;
type Options = NonNullable<Parameters<typeof router.reload>[0]>;

/**
 * Wait for an Inertia visit, whatever becomes of it. `slowParts` only for a page
 * that stays: React holds back other transitions while an action is pending, so
 * waiting would keep the slow parts of a new page from appearing one by one.
 */
function visited(visit: (options: Options) => void, stays = true, leaves = false): Promise<{ slowParts?: Promise<void>; ignored?: boolean; shown?: () => Promise<void>; failed?: Failure }> {
  return new Promise((resolve) => {
    let running = 0; // More than one when Inertia follows a redirect.
    let settled = false;
    let failed: Failure;
    let shown: (() => Promise<void>) | undefined;
    let page: Page | undefined;
    let slowParts: Promise<void> | undefined;
    const settle = () => {
      settled = true;
      shown = undefined; // It can end between `onBeforeUpdate` and the page.
    };
    const fail = (reason: Failure) => {
      settle();
      if (!leaves) return;
      failed = reason;
      return false; // Inertia would show it in a window, or report it.
    };
    const arrived = (page: Page | undefined) => {
      settled = true;
      if (page && stays) slowParts = slowPartsArrived(page.props, page.version);
    };
    visit({
      onCancelToken: () => void running++,
      onBeforeUpdate: (next: Page) => {
        page = next;
        shown = nextOnScreen(); // Now, not at the start: until here it may be a refresh of the page that the visitor leaves.
      },
      onSuccess: (page: Page) => arrived(page),
      onError: () => arrived(page), // The page has validation messages. It has arrived all the same.
      onCancel: settle,
      onHttpException: ({ status, headers }: { status: number; headers: Record<string, string> }) => {
        if (headers['x-inertia']) return settle(); // The app has a page for this error.
        return fail(status === 204 || headers['content-disposition']?.startsWith('attachment') ? 'download' : 'page');
      },
      onNetworkError: () => fail('page'),
      onFinish: () => {
        if (--running === 0) resolve({ ...(slowParts && { slowParts }), ignored: !settled, ...(shown && { shown }), ...(failed && { failed }) });
      },
    });
    // The app stopped it, in a listener of Inertia's `before` event.
    if (running === 0) resolve({});
  });
}
