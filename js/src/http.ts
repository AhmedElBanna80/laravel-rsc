// Inertia's HTTP client, extended. It answers some visits itself with a page that is
// already here, and lets others bring the slow parts of their page along.

// @ts-ignore: with TypeScript's Node rules, the types of this package do not resolve.
import * as inertia from '@inertiajs/core';
import { http, router } from '@inertiajs/react';

import { isAddressed, throughCdn } from './cdn.js';
import { slowPartsFrom } from './decoder.js';
import { throughFiles } from './files.js';
import { changesByActions, pageOf } from './long-list.js';
import { whenOnline } from './offline.js';
import { readLines } from './rows.js';
import { liveIn, onlySlots, open, slotOf, type PageData } from './slot-state.js';

type Config = { method: string; url: string; data?: unknown; params?: unknown; headers?: Record<string, unknown>; signal?: AbortSignal };
type Answer = { status: number; data: string; headers: Record<string, string> };
type InertiaError = new (message: string, ...more: unknown[]) => Error;
const { HttpCancelledError, HttpNetworkError, HttpResponseError, mergeDataIntoQueryString } = inertia as unknown as {
  HttpCancelledError: InertiaError;
  HttpNetworkError: InertiaError;
  HttpResponseError: InertiaError;
  mergeDataIntoQueryString: (method: 'get', url: string, data: unknown) => [url: string, data: unknown];
};
type Client = { request: (config: Config) => Promise<Answer> };

const getClient = () => http.getClient() as unknown as Client;
/** The class of the client that Inertia has when the app does not choose one. */
const InertiaClient = getClient().constructor;

const ANSWER = 'X-Rsc-Answer';
/** The page that the next visit with this number in its headers gets. */
let answer = { number: 0, page: '' };
let extended: Client | undefined;

/** Call it when the app may have chosen a client: that one gets everything else. */
export function extendClient(): void {
  const own = getClient();
  if (own === extended) return;
  extended = {
    request: async (config) => {
      if (config.headers?.[ANSWER] === String(answer.number)) {
        return processed({ status: 200, data: answer.page, headers: { 'x-inertia': 'true' } });
      }
      // An app's own client may do things that this one does not know of.
      const sendNow = (config: Config) => (own instanceof InertiaClient && isVisit(config) ? visit(config) : own.request(config));
      const send = (config: Config) => throughFiles(config, addressOf, (config) => throughCdn(config, sendNow));
      const ask = async (config: Config) => {
        const slot = open.current;
        if (!isReload(config, slot?.url ?? here())) return send(config);
        return slot ? both(send, config, slot) : withOpened(await send(config));
      };
      const isAgain = isReload(config, here());
      if (isAgain) running.add(config);
      try {
        return await (isPartial(config) ? upToDate(ask, config) : ask(config));
      } finally {
        if (isAgain) running.delete(config);
      }
    },
  };
  http.setClient(extended as unknown as Parameters<typeof http.setClient>[0]);
}

/** Headers for a visit that is not sent, but gets this page. */
export function answering(page: string): Record<string, string> {
  extendClient();
  answer = { number: answer.number + 1, page };
  return { [ANSWER]: String(answer.number) };
}

const processed = (response: Answer) => http.processResponse(response as never) as unknown as Promise<Answer>;

const addressOf = ({ url, params }: Config): string => (params == null ? url : mergeDataIntoQueryString('get', url, params)[0]);

function isVisit({ method, headers = {}, data, params }: Config): boolean {
  return method.toLowerCase() === 'get' && 'X-Inertia' in headers && !('X-Inertia-Partial-Component' in headers) && data == null && params == null;
}

const isPartial = ({ method, headers = {} }: Config): boolean => 'X-Inertia-Partial-Component' in headers && method.toLowerCase() === 'get';
const here = () => location.pathname + location.search;

/** Where actions come faster than answers, an older one is better than none. */
const TIMES = 3;

/**
 * Some props again, such as live ones. Inertia lets that run next to everything else, and shows what comes last. When an
 * action has changed the page meanwhile, or a long list has grown, the answer is of before that: it is asked for again.
 */
async function upToDate(ask: (config: Config) => Promise<Answer>, config: Config): Promise<Answer> {
  for (let time = 1; ; time++) {
    const from = here();
    const before = changesByActions();
    const answer = await ask(config);
    const now = here();
    // On another page Inertia ignores the answer.
    if (time === TIMES || config.signal?.aborted || pageOf(now) !== pageOf(from)) return answer;
    if (now === from && changesByActions() === before) return answer;
    // The address of a list says how many rows it has.
    const { pathname, search } = new URL(config.url, location.href);
    if (pathname + search === from) config = { ...config, url: location.origin + now };
  }
}

/** Does it ask again for the page that is on screen? */
function isReload({ method, headers = {}, url }: Config, current: string): boolean {
  if (!('X-Inertia' in headers) || 'X-Rsc-Slot' in headers || method.toLowerCase() !== 'get') return false;
  const { pathname, search } = new URL(url, location.href);
  return pathname + search === current;
}

/** Requests for the page on screen, or for some of its props, without an answer yet. */
const running = new Set<Config>();

/**
 * Opening something changes the address, and Inertia then cancels these requests: what they were sent for would never be
 * shown. Call this before, and what it returns after that.
 */
export function unanswered(): () => void {
  const before = [...running];
  return () => {
    const lost = before.filter(({ signal }) => signal?.aborted).map(({ headers }) => headers![ONLY]);
    if (lost.length === 0) return;
    router.reload({ preserveErrors: true, ...(lost.every(Boolean) && { only: [...new Set(lost.join().split(','))] }) });
  };
}

/**
 * The page has another one open in a `<Slot>`, and the address is of that one. Both are asked for, and Inertia gets them
 * as the one page that they are. For some props, for example after a broadcast, only the one that has them is asked for.
 */
async function both(send: (config: Config) => Promise<Answer>, config: Config, { name, behind, url }: { name: string; behind: string; url: string }): Promise<Answer> {
  const headers = config.headers!;
  // Of now: the visitor may be elsewhere when the answers come.
  const { component, version, encryptHistory, sharedProps } = open.page!;
  const isWhole = !isPartial(config);
  const only = String(headers[ONLY] ?? '').split(',').filter(Boolean);
  const ofBack = only.filter((prop) => slotOf(prop) === undefined);
  const wantsSlot = isWhole || ofBack.length < only.length;
  const wantsBack = isWhole || ofBack.length > 0 || !wantsSlot;
  const forSlot = Object.fromEntries(Object.entries(headers).filter(([key]) => !/^X-Inertia-(Partial|Reset)/i.test(key)));
  const [back, front] = await Promise.all([
    wantsBack ? send({ ...config, url: location.origin + behind, headers: { ...headers, ...(!isWhole && wantsSlot && { [ONLY]: ofBack.join(',') }) } }) : undefined,
    wantsSlot ? send({ ...config, headers: { ...forSlot, 'X-Rsc-Slot': name } }).catch(refused) : undefined,
  ]);
  await settled();
  const unchanged = () => ({ status: 200, headers: { 'x-inertia': 'true' }, data: JSON.stringify({ component, version, encryptHistory, sharedProps, props: {}, url: here() }) });
  // With the whole page again, what is open closes.
  const askForAll = () => void setTimeout(() => open.current?.url === url && router.reload());
  if (back && !isOf(back, behind)) {
    // Inertia would put some props of another page between the ones that are here, and leave open what is open.
    if (isWhole || !back.headers['x-inertia']) return back;
    askForAll();
    return unchanged();
  }
  const answer = back ?? unchanged();
  // Something else has been opened meanwhile, or this was closed.
  if (open.current?.url !== url) return withOpened(answer);
  // Without an answer it stays as it is.
  if (wantsSlot && !front) return withOpened(answer);
  const page = JSON.parse(answer.data) as PageData;
  const opened = front && contentOf(front, url);
  if (front && !opened) {
    // It is gone, for example because an action has deleted it. The page behind is left.
    if (isWhole) return answer;
    askForAll();
  }
  const props = { ...page.props, ...(opened && { [`${opened.prop}@${name}`]: opened.page.props[opened.prop] }), ...(isWhole && { $slot: { name, behind } }) };
  const liveProps = { ...page.liveProps, ...(opened && liveIn(name, opened.prop, opened.page)) };
  return { ...answer, data: JSON.stringify({ ...page, url, props, liveProps }) };
}

/** Is it gone, or not for this visitor? No connection, a server that fails, or too many requests say nothing about that. */
function refused({ response }: { response?: Answer }): Answer | undefined {
  return response && response.status < 500 && ![408, 419, 429].includes(response.status) ? response : undefined;
}

/** While something opens or closes, the address is a moment ahead of what React shows. */
async function settled(): Promise<void> {
  for (let time = 0; time < 20 && open.current && here() !== open.current.url; time++) await new Promise((resolve) => setTimeout(resolve, 10));
}

/** Is it a page at this path? It is another one after a redirect, for example to the login page. */
function isOf(answer: Answer, behind: string): boolean {
  if (!answer.headers['x-inertia']) return false;
  const path = (url: string) => new URL(url, location.href).pathname;
  return path((JSON.parse(answer.data) as PageData).url) === path(behind);
}

/** The page with what is open in it now, which may have been opened after the page was asked for. */
function withOpened(answer: Answer): Answer {
  const { current, page: shown } = open;
  if (!current || !shown || !isOf(answer, current.behind)) return answer;
  const page = JSON.parse(answer.data) as PageData;
  const props = { ...page.props, ...onlySlots(shown.props), $slot: shown.props.$slot };
  return { ...answer, data: JSON.stringify({ ...page, url: current.url, props, liveProps: { ...page.liveProps, ...onlySlots(shown.liveProps) } }) };
}

const ONLY = 'X-Inertia-Partial-Data';

/** The page that is open in a `<Slot>`, unless the answer is something else. */
function contentOf(answer: Answer, url: string): { page: PageData; prop: string } | undefined {
  if (!answer.headers['x-inertia']) return undefined;
  const page = JSON.parse(answer.data) as PageData;
  const prop = Object.keys(page.props).find((key) => isContent(page.props[key]));
  return prop === undefined || page.url !== url ? undefined : { page, prop };
}
const isContent = (value: unknown): boolean => typeof value === 'object' && value !== null && '$rsc' in value;

/** One request brings the page and then its slow parts. The rest is as in Inertia's own client. */
async function visit(config: Config): Promise<Answer> {
  const asked = (await http.processRequest(config as never)) as unknown as Config;
  const { headers, signal } = asked;
  const url = addressOf(asked);
  const abort = new AbortController();
  const cancel = () => abort.abort();
  signal?.addEventListener('abort', cancel);
  let answer: Answer;
  try {
    if (signal?.aborted) cancel();
    const response = await whenOnline(
      () =>
        fetch(url, {
          headers: { 'X-Requested-With': 'XMLHttpRequest', ...(headers as Record<string, string>), 'X-Rsc-Visit': '1' },
          signal: abort.signal,
          ...(isAddressed(url) && { cache: 'no-cache' as const }),
        }),
      abort.signal,
    );
    const id = response.headers.get('X-Rsc-Content');
    let data: string;
    if (id === null || !response.body) {
      data = await response.text();
    } else {
      const lines = readLines(response.body);
      const page = await lines.next();
      if (page.done) throw new Error('The answer ended before the page had arrived.');
      data = page.value;
      slowPartsFrom(lines, id, abort);
    }
    answer = { status: response.status, data, headers: Object.fromEntries(response.headers) };
    if (response.status >= 400) throw new HttpResponseError(`Request failed with status ${response.status}`, answer, url);
  } catch (error) {
    let failure = error as Error;
    if (!(failure instanceof HttpResponseError)) {
      failure = signal?.aborted ? new HttpCancelledError('Request was cancelled', url) : new HttpNetworkError('Network error', url, error);
    }
    await http.processError(failure as never);
    throw failure;
  } finally {
    // From here on, whoever shows the slow parts decides.
    signal?.removeEventListener('abort', cancel);
  }
  return processed(answer);
}
