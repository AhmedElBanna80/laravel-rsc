// Rows of server content that arrive after the page: from inline scripts on a
// first visit, from one extra request after a navigation.

import { addressed } from './cdn.js';
import { unlessLeaving, whenOnline } from './offline.js';

/**
 * On a first visit, the number the content has in that response. After a
 * navigation the response is another one, and the name of the prop is used.
 */
export type Label = number | string;
/** A `null` row ends that content. */
export type LabelledRow = [Label, string | null];
type Part = {
  stream: ReadableStream<Uint8Array>;
  controller: ReadableStreamDefaultController<Uint8Array>;
  done: boolean;
  /** Settles with the last row, or with the failure. */
  ended: Promise<void>;
  end: (failure?: Error) => void;
};

const encoder = new TextEncoder();

/** Hands each row to the stream of the content it belongs to. */
export class Rows {
  readonly #parts = new Map<Label, Part>();
  #failure: Error | undefined;

  /** The rows of one content. Each stream can be read once. */
  stream(label: Label): ReadableStream<Uint8Array> {
    return this.#part(label).stream;
  }

  /** Settles when all rows of one content have arrived, or will not. */
  ended(label: Label): Promise<void> {
    return this.#part(label).ended;
  }

  add([label, row]: LabelledRow): void {
    const part = this.#part(label);
    if (part.done) return;
    if (row !== null) return part.controller.enqueue(encoder.encode(row));
    part.done = true;
    part.controller.close();
    part.end();
  }

  /** Nothing more will come. Content that has not ended has failed. */
  stop(failure: Error): void {
    this.#failure ??= failure;
    for (const part of this.#parts.values()) fail(part, this.#failure);
  }

  #part(label: Label): Part {
    let part = this.#parts.get(label);
    if (part === undefined) {
      let controller!: Part['controller'];
      const stream = new ReadableStream<Uint8Array>({ start: (c) => void (controller = c), cancel: () => void (part!.done = true) });
      let end!: Part['end'];
      const ended = new Promise<void>((resolve, reject) => {
        end = (failure) => (failure ? reject(failure) : resolve());
      });
      ended.catch(() => {}); // The stream fails too.
      part = { stream, controller, done: false, ended, end };
      this.#parts.set(label, part);
      if (this.#failure) fail(part, this.#failure);
    }
    return part;
  }
}

function fail(part: Part, failure: Error): void {
  if (part.done) return;
  part.done = true;
  part.controller.error(failure);
  part.end(failure);
}

/** The rows that inline scripts add to the document, already there or still to come. */
export function followDocument(rows: Rows): void {
  const holder = globalThis as unknown as { __rsc?: LabelledRow[] };
  const queue = (holder.__rsc ??= []);
  queue.splice(0).forEach((row) => rows.add(row));
  queue.push = (...added) => {
    added.forEach((row) => rows.add(row));
    return 0;
  };
  // Every inline script has run by then, also when the connection was lost.
  const end = () => rows.stop(new Error('The page ended before all of its server content had arrived.'));
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', end, { once: true });
  else end();
}

/** Ask for the rows of a page's content again, all of them. Aborting is not a failure. */
export async function requestRows(rows: Rows, { url, build }: { url: string; build: string }, version: string | null, signal: AbortSignal, slot?: string): Promise<void> {
  try {
    const headers: Record<string, string> = { Accept: 'application/json', 'X-Inertia': 'true', 'X-Rsc-Stream': '1' };
    if (version !== null) headers['X-Inertia-Version'] = version;
    if (slot !== undefined) headers['X-Rsc-Slot'] = slot;
    const { url: address } = addressed({ method: 'get', url, headers });
    const response = await whenOnline(() => fetch(address, { headers, signal }), signal);
    const answered = response.headers.get('X-Rsc-Build') ?? build;
    if (response.status === 409 || response.redirected || answered !== build) {
      // The app or its assets have changed, or the page now leads elsewhere, for
      // example to the login page. Loading the document settles both.
      window.location.assign(response.headers.get('X-Inertia-Location') ?? url);
      return;
    }
    // Any status: a "not found" page can have slow parts too.
    if (!response.body || !response.headers.get('Content-Type')?.includes('ndjson')) {
      throw new Error(`The server content of ${url} could not be loaded (status ${response.status}).`);
    }
    await addLines(rows, readLines(response.body), signal);
  } catch (error) {
    if (!signal.aborted) rows.stop(error instanceof Error ? error : new Error(String(error)));
  }
}

/** Every row in `lines`. Content that has not ended by then has failed. */
export async function addLines(rows: Rows, lines: AsyncIterable<string>, signal: AbortSignal): Promise<void> {
  try {
    await unlessLeaving(async () => {
      for await (const line of lines) rows.add(JSON.parse(line) as LabelledRow);
    });
    rows.stop(new Error('The response ended before all of its server content had arrived.'));
  } catch (error) {
    if (!signal.aborted) rows.stop(error instanceof Error ? error : new Error(String(error)));
  }
}

export async function* readLines(body: ReadableStream<Uint8Array>): AsyncGenerator<string, void> {
  const reader = body.getReader();
  const decoder = new TextDecoder();
  let rest = '';
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return;
    const lines = (rest + decoder.decode(value, { stream: true })).split('\n');
    rest = lines.pop()!;
    yield* lines;
  }
}
