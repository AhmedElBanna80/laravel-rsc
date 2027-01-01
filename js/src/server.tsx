// Inertia's Node process, for pages with server content. It renders the page with
// its fallbacks, as Inertia expects, and then goes on: Rust brings the slow parts,
// and gets the HTML that React makes of them. See crates/inertia-rsc/src/node.rs.
//
// Everything goes through the one function that Inertia's server calls.

import { AsyncLocalStorage } from 'node:async_hooks';
import cluster from 'node:cluster';
import { randomUUID } from 'node:crypto';
import { subscribe } from 'node:diagnostics_channel';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { Writable } from 'node:stream';
import { json } from 'node:stream/consumers';

import { createInertiaApp } from '@inertiajs/react';
import type { ComponentType, ReactElement, ReactNode } from 'react';
import { renderToPipeableStream, renderToStaticMarkup } from 'react-dom/server';

import * as scripts from './clients.js';
import { decodeDocument, isServerContent } from './decoder.js';
import { keeping } from './pages.js';
import type { LabelledRow, Rows } from './rows.js';
import { NoncePlace, ServerInserted, type Insert } from './server-inserted.js';

type Page = { component: string; props: Record<string, unknown>; url: string };
type AppProps = { onHeadUpdate?: ((elements: string[]) => void) | undefined };
type Setup = (options: { el: null; App: ComponentType<AppProps>; props: AppProps }) => ReactNode;
/** What `createInertiaApp` takes, except `page` and `render`. */
export type RenderPagesOptions = { resolve: (name: string) => unknown; setup?: Setup } & Record<string, unknown>;
type Rendered = { head: string[]; body: string };

/** From Rust: rows for a page that is being rendered, or a wait for its HTML. */
type Message = { id: string; rows?: LabelledRow[]; end?: boolean; wait?: boolean };
type Answer = Rendered;
/** In the head of an answer: no more HTML will come. Vite's dev server adds lines of its own. */
const DONE = 'done';
/** With `DONE`: this process does not know the page. Rust says so in its log. */
const GONE = 'gone';

/** Where the HTML goes in what Inertia returns. Nothing in a page can contain it. */
const PLACE = `<!--${randomUUID()}-->`;

/**
 * For `createServer` in `ssr.tsx`. It takes the options of `createInertiaApp`:
 *
 *     createServer(renderPages({ resolve: (name) => pages[`./pages/${name}.tsx`] }));
 */
export function renderPages({ setup = ({ App, props }) => <App {...props} />, ...options }: RenderPagesOptions) {
  startAgain();
  stayConnected();
  sayWhichReact();
  return leavingWarnings(async (page: Page): Promise<Rendered | undefined> => {
    const message = (page as unknown as { $rsc?: Message }).$rsc;
    if (message !== undefined) return answer(message);

    const contents = Object.values(page.props).filter(isServerContent);
    const { trees, rows } = decodeDocument(contents);
    // What cannot be decoded is reported by <Rsc>.
    await Promise.allSettled(trees);

    let head: string[] = [];
    let app: ReactElement | undefined;
    const create = createInertiaApp as unknown as (options: object) => Promise<Rendered | undefined>;
    const rendered = await create({
      ...options,
      page,
      setup: (given: Parameters<Setup>[0]) => setup({ ...given, props: keeping({ ...given.props, onHeadUpdate: (elements: string[]) => void (head = elements) }) }),
      // Inertia wants a text at once, and React needs a moment.
      render: (element: ReactElement) => {
        app = element;
        return PLACE;
      },
    });
    if (rendered === undefined || app === undefined) return rendered;

    const id = rows && contents.find(({ open }) => open !== undefined)!.id!;
    // It has fallbacks for good: what is behind them is not the same for everyone.
    const stored = contents.find((content) => content.stored);
    // Another piece of content on the page may have no part that waits, and so no id.
    const waiting = contents.find((content) => content.stored && content.id !== undefined);
    // A slow part may have a script that Rust does not know of yet. Its place is the id too.
    const nonce = contents.find((content) => content.nonce !== undefined)?.nonce ?? id ?? waiting?.id;
    if (nonce !== undefined) app = <NoncePlace value={nonce}>{app}</NoncePlace>;
    const rendering = new Rendering(rows, id ?? waiting?.id, stored !== undefined);
    const html = await rendering.start(app);
    // Without a mark Rust asks for nothing more. A slow part may be where nothing is drawn yet, such as in a closed dialog.
    const goesOn = id !== undefined && renderings.has(id);
    const own = goesOn && !stored && cluster.isWorker ? await ownPort().then((port) => `:${port}`, () => '') : ''; // At worst another process is asked.
    const mark = stored ? '<!--rsc-html:stored-->' : !goesOn ? '' : `<!--rsc-html:${id}${own}-->`;
    return { head: [...head, ...rendering.inserted()], body: rendered.body.replace(PLACE, () => html) + mark };
  });
}

/** Rust keeps a connection that is idle for 90 seconds, and Node only for 5. What Rust sends in the moment in which Node closes it
 * is lost: then a page has no HTML, or none for its slow parts. So a connection that had a request is closed by Rust. */
const IDLE = 95_000;

/** Inertia makes the server and keeps it to itself. Node tells of it with each request, before the answer. */
function stayConnected(): void {
  if (shared.__rscStaysConnected) return;
  shared.__rscStaysConnected = true;
  subscribe('http.server.request.start', (message) => {
    const { server } = message as { server: Server };
    // 0 is for ever.
    if (server.keepAliveTimeout > 0 && server.keepAliveTimeout < IDLE) server.keepAliveTimeout = IDLE;
  });
}

/** How long a process must have worked. One that crashes at once would otherwise keep the computer busy. */
const WORKED = 10_000;

/** So many in a row that ended before they could answer: another one will not do better, for example with a broken build. */
const ATTEMPTS = 10;

/** With `cluster: true` Inertia starts the processes, but none in the place of one that has crashed. */
function startAgain(): void {
  // Once, also when Vite's dev server loads this file again.
  if (!cluster.isPrimary || shared.__rscStartsAgain) return;
  shared.__rscStartsAgain = true;
  const started = new Map<number, number>();
  const answered = new Set<number>();
  let worked = false;
  let failed = 0;
  cluster.on('listening', ({ id }) => {
    worked = true;
    failed = 0;
    answered.add(id);
  });
  cluster.on('fork', ({ id }) => started.set(id, Date.now()));
  cluster.on('exit', (worker, code, signal) => {
    const wait = Date.now() - (started.get(worker.id) ?? 0) < WORKED ? 1000 : 0;
    started.delete(worker.id);
    // On purpose, or it never worked, for example because the port is in use.
    const hasAnswered = answered.delete(worker.id);
    if (worker.exitedAfterDisconnect || !worked) return;
    if (!hasAnswered && ++failed >= ATTEMPTS) {
      console.error(`Node process ${worker.process.pid} has stopped before it could answer, like ${ATTEMPTS - 1} before it. No other one is started.`);
      // This process ends with the last of them, and what has started it can see that something is wrong.
      process.exitCode = 1;
      return;
    }
    console.error(`Node process ${worker.process.pid} has stopped (${signal ?? `code ${code}`}). It is started again.`);
    setTimeout(() => cluster.fork(), wait);
  });
}

/**
 * Pages whose slow parts are still to come, by the id of their content. For the
 * whole process: Vite's dev server can load this file again for each request.
 */
const shared = globalThis as unknown as { __rscRenderings?: Map<string, Rendering>; __rscWarn?: typeof console.warn; __rscRunning?: number; __rscStartsAgain?: boolean; __rscStaysConnected?: boolean; __rscSaid?: boolean };
const renderings = (shared.__rscRenderings ??= new Map());

/** React's development build in Node is several times slower, and warns about keys that Rust has checked. */
function sayWhichReact(): void {
  if (scripts.dev || process.env.NODE_ENV === 'production' || shared.__rscSaid) return;
  shared.__rscSaid = true;
  warn('inertia-rsc: these are scripts for production, but React runs as for development, which is slow. Start this process with NODE_ENV=production.');
}

/**
 * Inertia's server mutes `console.warn` during each request, and then puts back what
 * it found. Requests that wait for HTML overlap, and what one of them found can be the
 * mute of another. So the real one is put back when no request is left.
 */
function leavingWarnings<T>(render: (page: Page) => Promise<T>): (page: Page) => Promise<T> {
  return async (page) => {
    shared.__rscRunning = (shared.__rscRunning ?? 0) + 1;
    try {
      return await render(page);
    } finally {
      shared.__rscRunning--;
      // Inertia first puts back what it found.
      setImmediate(() => {
        if (shared.__rscRunning === 0) console.warn = warn;
      });
    }
  };
}
const warn = (shared.__rscWarn ??= console.warn);

/** Rust asks again well within this time, unless the visitor has left. */
const ABANDONED = 30_000;
/** How long a request waits for HTML. Rust allows twice as much. */
const WAIT = 10_000;
/** What React may still need after the last row. */
const FINISH = 5_000;
/** For the page itself. Inertia's gateway gives up after five seconds. */
const START = 4_000;

/**
 * A timer that does not keep the page in memory. Node keeps with each one what the code around it
 * has in an `AsyncLocalStorage`, and React has all of the page there.
 */
const outside = AsyncLocalStorage.snapshot();
const timer = (run: () => void, ms: number): NodeJS.Timeout => outside(() => setTimeout(run, ms).unref());

class Rendering {
  readonly #rows: Rows | undefined;
  readonly #id: string | undefined;
  readonly #once: boolean;
  /** What `useServerInsertedHTML` was given. */
  readonly #inserts: Insert[] = [];
  #html = '';
  #done = false;
  #wake: () => void = () => {};
  #abort: () => void = () => {};
  #abandoned: NodeJS.Timeout | undefined;
  /** After the last row, and then until the last HTML is fetched. */
  #last: NodeJS.Timeout | undefined;

  constructor(rows: Rows | undefined, id: string | undefined, once: boolean) {
    this.#rows = rows;
    this.#id = id;
    this.#once = once;
  }

  /** The page as far as it is ready: with slow parts to come, their fallbacks. */
  start(app: ReactElement): Promise<string> {
    return new Promise((resolve, reject) => {
      // Then what is still waiting is left to the browser.
      const late = setTimeout(() => this.#abort(), START);
      const { pipe, abort } = renderToPipeableStream(<ServerInserted value={(insert) => void this.#inserts.push(insert)}>{app}</ServerInserted>, {
        // Rust puts the real nonce there, or none.
        ...(this.#id !== undefined && { nonce: this.#id }),
        // A large part goes in its place too. React would send it later, by script.
        progressiveChunkSize: Infinity,
        // What fails is drawn again in the browser, which gets the digest.
        onError: (error: unknown) => {
          const { digest } = error as { digest?: string };
          // A digest means that Rust has logged it.
          if (digest === undefined && !this.#done) console.error(error);
          return digest;
        },
        onShellError: (error) => {
          clearTimeout(late);
          reject(error);
        },
        [this.#id === undefined ? 'onAllReady' : 'onShellReady']: () => {
          clearTimeout(late);
          // After React is done here: it may be in the middle of `abort`.
          queueMicrotask(() => {
            // React writes what it has during this call.
            pipe(this.#output());
            resolve(this.#take());
            if (this.#once) this.#stop();
            else if (this.#id !== undefined && !this.#done) this.#stay(this.#id);
          });
        },
      });
      this.#abort = abort;
    });
  }

  #output(): Writable {
    const decoder = new TextDecoder();
    return new Writable({
      write: (chunk: Uint8Array, _, next) => {
        this.#html += decoder.decode(chunk, { stream: true });
        // In a moment: React writes one part in several pieces.
        setImmediate(() => this.#wake());
        next();
      },
      final: (next) => {
        this.#finish();
        next();
      },
    });
  }

  #stay(id: string): void {
    renderings.set(id, this);
    this.touch();
  }

  /** Rust is still there. */
  touch(): void {
    clearTimeout(this.#abandoned);
    if (!this.#done) this.#abandoned = timer(() => this.#stop(), ABANDONED);
  }

  add(rows: LabelledRow[], end: boolean): void {
    rows.forEach((row) => this.#rows!.add(row));
    if (end && !this.#done) this.#last = timer(() => this.#stop(), FINISH);
  }

  async wait(): Promise<Answer> {
    if (this.#html === '' && !this.#done) {
      let enough: NodeJS.Timeout | undefined;
      await new Promise<void>((resolve) => {
        this.#wake = resolve;
        enough = timer(resolve, WAIT);
      });
      clearTimeout(enough);
    }
    const html = this.#take();
    // The styles of this part, before the part.
    const answer = { head: this.#done ? [DONE] : [], body: html && this.inserted().join('') + html };
    if (this.#done) this.#forget();
    return answer;
  }

  /** What is new for the HTML that was just taken. */
  inserted(): string[] {
    return this.#inserts.flatMap((insert) => {
      try {
        return renderToStaticMarkup(insert()) || [];
      } catch (error) {
        console.error(error);
        return [];
      }
    });
  }

  #take(): string {
    const html = this.#html;
    this.#html = '';
    return html;
  }

  #stop(): void {
    if (this.#done) return;
    this.#finish();
    this.#abort();
  }

  #finish(): void {
    this.#done = true;
    clearTimeout(this.#abandoned);
    clearTimeout(this.#last);
    this.#wake();
    // The last HTML is still to be fetched. A page without slow parts was sent as a whole.
    if (this.#id !== undefined && renderings.get(this.#id) === this) this.#last = timer(() => this.#forget(), WAIT);
  }

  #forget(): void {
    clearTimeout(this.#last);
    if (this.#id !== undefined) renderings.delete(this.#id);
  }
}

let port: Promise<number> | undefined;

/**
 * With `cluster: true` several processes share Inertia's address, and only one of them has the
 * page. It tells Rust where to reach it, and answers there as Inertia's server does.
 */
function ownPort(): Promise<number> {
  return (port ??= new Promise((resolve, reject) => {
    const server = createServer(async (request, response) => {
      let answered: Answer | undefined;
      try {
        answered = await answer((await json(request) as { $rsc: Message }).$rsc);
      } catch {
        // It is no message of Rust. The process goes on for the others.
      }
      response.writeHead(answered ? 200 : 400, { 'Content-Type': 'application/json' });
      response.end(JSON.stringify(answered ?? {}));
    });
    server.once('error', (error) => {
      port = undefined; // The next page tries again.
      reject(error);
    });
    // `exclusive`: otherwise the processes share this one too.
    server.listen({ port: 0, host: '127.0.0.1', exclusive: true }, () => resolve((server.address() as AddressInfo).port));
  }));
}

async function answer({ id, rows, end = false, wait }: Message): Promise<Answer> {
  const rendering = renderings.get(id);
  // For example because the process was started again: this one has not rendered the page.
  if (rendering === undefined) return { head: [DONE, GONE], body: '' };
  rendering.touch();
  if (rows) rendering.add(rows, end);
  return wait ? rendering.wait() : { head: [], body: '' };
}
