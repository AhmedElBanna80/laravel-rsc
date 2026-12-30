// Inertia's HTTP client, extended. It answers some visits itself with a page that is
// already here, and lets others bring the slow parts of their page along.

// @ts-ignore: with TypeScript's Node rules, the types of this package do not resolve.
import * as inertia from '@inertiajs/core';
import { http, router } from '@inertiajs/react';

import { isAddressed, throughCdn } from './cdn.js';
import { slowPartsFrom } from './decoder.js';
import { changesByActions, pageOf } from './long-list.js';
import { whenOnline } from './offline.js';
import { readLines } from './rows.js';
import { liveIn, open, slotOf, type PageData } from './slot-state.js';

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
      const send = (config: Config) => throughCdn(config, (config) => (own instanceof InertiaClient && isVisit(config) ? visit(config) : own.request(config)));
      const ask = (config: Config) => {
        const slot = open.current;
        return slot && isReload(config, slot.url) ? both(send, config, slot) : send(config);
      };
      return isPartial(config) ? upToDate(ask, config) : ask(config);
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
  const { pathname, search } = new URL(url, location.href);
  return method.toLowerCase() === 'get' && 'X-Inertia' in headers && !('X-Rsc-Slot' in headers) && pathname + search === current;
}

/**
 * The page has another one open in a `<Slot>`, and the address is of that one. Both are asked
 * for, and Inertia gets them as the one page that they are.
 */
async function both(send: (config: Config) => Promise<Answer>, config: Config, slot: { name: string; behind: string; url: string }): Promise<Answer> {
  const { name, behind, url } = slot;
  const headers = config.headers!;
  const forSlot = Object.fromEntries(Object.entries(headers).filter(([key]) => !/^X-Inertia-(Partial|Reset)/i.test(key)));
  const askForSlot = () => send({ ...config, headers: { ...forSlot, 'X-Rsc-Slot': name } });
  if ('X-Inertia-Partial-Component' in headers) return some(send, askForSlot, config, slot);
  const [back, front] = await Promise.all([send({ ...config, url: location.origin + behind }), askForSlot().catch(() => undefined)]);
  if (!back.headers['x-inertia']) return back;
  const page = JSON.parse(back.data) as PageData;
  const opened = contentOf(front, url);
  // It is gone, for example because an action has deleted it. The page behind is left.
  if (!opened) return back;
  const props = { ...page.props, [`${opened.prop}@${name}`]: opened.page.props[opened.prop], $slot: { name, behind } };
  const liveProps = { ...page.liveProps, ...liveIn(name, opened.prop, opened.page) };
  return { ...back, data: JSON.stringify({ ...page, url, props, liveProps }) };
}

/** Some props, for example after a broadcast. What is open is only asked for when it is one of them. */
async function some(send: (config: Config) => Promise<Answer>, askForSlot: () => Promise<Answer>, config: Config, { name, behind, url }: { name: string; behind: string; url: string }): Promise<Answer> {
  const headers = config.headers!;
  const only = String(headers[ONLY] ?? '').split(',').filter(Boolean);
  const ofBack = only.filter((prop) => slotOf(prop) === undefined);
  const wantsSlot = ofBack.length < only.length;
  const [back, front] = await Promise.all([
    wantsSlot && ofBack.length === 0 ? undefined : send({ ...config, url: location.origin + behind, headers: { ...headers, ...(wantsSlot && { [ONLY]: ofBack.join(',') }) } }),
    wantsSlot
      ? askForSlot().catch((error: { response?: Answer }) => {
          if (error.response) return error.response;
          return undefined; // No connection. What is open stays: Inertia asks again after that.
        })
      : undefined,
  ]);
  if (back && !back.headers['x-inertia']) return back;
  const { component, version } = open.page!;
  const page = back ? (JSON.parse(back.data) as PageData) : { component, version, props: {} };
  const opened = contentOf(front, url);
  // It is gone. With the whole page again, it closes.
  if (front && !opened) setTimeout(() => open.current?.url === url && router.reload());
  const props = { ...page.props, ...(opened && { [`${opened.prop}@${name}`]: opened.page.props[opened.prop] }) };
  return { ...(back ?? { status: 200, headers: { 'x-inertia': 'true' } }), data: JSON.stringify({ ...page, url, props }) };
}

const ONLY = 'X-Inertia-Partial-Data';

/** The page that is open in a `<Slot>`, unless the answer is something else. */
function contentOf(answer: Answer | undefined, url: string): { page: PageData; prop: string } | undefined {
  if (!answer?.headers['x-inertia']) return undefined;
  const page = JSON.parse(answer.data) as PageData;
  const prop = Object.keys(page.props).find((key) => isContent(page.props[key]));
  return prop === undefined || page.url !== url ? undefined : { page, prop };
}
const isContent = (value: unknown): boolean => typeof value === 'object' && value !== null && '$rsc' in value;

/** One request brings the page and then its slow parts. The rest is as in Inertia's own client. */
async function visit(config: Config): Promise<Answer> {
  const { params, headers, signal, url: address } = (await http.processRequest(config as never)) as unknown as Config;
  const url = params == null ? address : mergeDataIntoQueryString('get', address, params)[0];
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
