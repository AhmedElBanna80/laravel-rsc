// Inertia's HTTP client, extended. It answers some visits itself with a page that is
// already here, and lets others bring the slow parts of their page along.

import { http } from '@inertiajs/react';

import { slowPartsFrom } from './decoder.js';
import { readLines } from './rows.js';

type Config = { method: string; url: string; data?: unknown; params?: unknown; headers?: Record<string, unknown>; signal?: AbortSignal };
type Answer = { status: number; data: string; headers: Record<string, string> };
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
      return own instanceof InertiaClient && isVisit(config) ? visit(config, own) : own.request(config);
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

/** One request brings the page and then its slow parts. */
async function visit(config: Config, own: Client): Promise<Answer> {
  const { url, headers, signal } = (await http.processRequest(config as never)) as unknown as Config;
  // Inertia's own client reports what goes wrong to the app's `http.onError`, and so
  // does this one. Inertia itself needs no particular class of error.
  const report = (error: Error, more: object) => http.processError(Object.assign(error, { url }, more) as never);
  const abort = new AbortController();
  const cancel = () => abort.abort();
  signal?.addEventListener('abort', cancel);
  let answer: Answer;
  try {
    if (signal?.aborted) cancel();
    const response = await fetch(url, {
      headers: { 'X-Requested-With': 'XMLHttpRequest', ...(headers as Record<string, string>), 'X-Rsc-Visit': '1' },
      signal: abort.signal,
    });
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
  } catch (error) {
    // Inertia's own client knows how to say that a visit was cancelled. It sends nothing.
    if (signal?.aborted) return own.request(config);
    await report(error as Error, { name: 'HttpNetworkError' });
    throw error;
  } finally {
    // From here on, whoever shows the slow parts decides.
    signal?.removeEventListener('abort', cancel);
  }
  if (answer.status < 400) return processed(answer);
  // Returned, not thrown: Inertia does the same with both.
  await report(new Error(`Request failed with status ${answer.status}`), { name: 'HttpResponseError', response: answer });
  return answer;
}
