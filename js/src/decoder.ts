// The only file that touches React's decoder and its internals.

import './registry.js'; // First: installs the globals the decoder reads when it loads.

import type { ReactNode } from 'react';

import * as scripts from './clients.js';
import { read } from './flight.js';
import { addLines, requestRows, Rows } from './rows.js';
import { nameOf, slotOf } from './slot-state.js';

/** What `rsc.render(...)` in Rust makes. Apps know it as `PublicContent`. */
export type ServerContent = {
  /** Marks the value as server content. The number is the format version. */
  readonly $rsc: number;
  readonly build: string;
  readonly dev: boolean;
  /** The request it answers: path and query. */
  readonly url: string;
  /** What the route names in the address. */
  readonly params?: Record<string, string>;
  readonly flight: string;
  /** Slow parts are still to come, under this number. */
  readonly open?: number;
  /** The page was fetched in advance without its slow parts. They do not follow. */
  readonly shell?: boolean;
  /**
   * It is the same for everyone. With `shell`, the page of this visitor, which has the rest,
   * is to be asked for.
   */
  readonly stored?: boolean;
  /** With `open`: different in each response, so that Inertia sees a new prop. */
  readonly id?: string;
  /** Only in development: what the page has waited for before anything could be shown. */
  readonly waited?: { readonly ms: number; readonly parts: readonly string[] };
  /** The app has pages that a CDN may keep: see cdn.ts. */
  readonly cdn?: boolean;
  /** This page is a file: see files.ts. */
  readonly as_file?: boolean;
  /** With `as_file`: the path that the site has on its host, unless it is the root. */
  readonly files_under?: string;
  /** Where the CSP nonce goes in a script of the app. */
  readonly nonce?: string;
};

/** Server content as React elements. A failure is a rejected promise. */
export type Tree = PromiseLike<ReactNode>;

const FORMAT = 2;

export function isServerContent(value: unknown): value is ServerContent {
  return typeof value === 'object' && value !== null && '$rsc' in value;
}

// By object, not by text: nothing is shared between requests in Node, and an
// entry goes away together with the page props that held it.
const decoded = new WeakMap<ServerContent, Tree>();
/** Open content of the first page. Its slow parts arrive with the document. */
const followed = new WeakSet<ServerContent>();

export const isDecoded = (content: ServerContent): boolean => decoded.has(content);

/** Do the slow parts of this content have to be asked for? */
export const needsRequest = (content: ServerContent): boolean => content.open !== undefined && !followed.has(content);

/**
 * What the value itself holds. The slow parts of open content stay pending:
 * React shows their fallbacks.
 */
export function decode(content: ServerContent): Tree {
  let tree = decoded.get(content);
  if (tree === undefined) {
    tree = refusal(content) ?? read(once(content));
    decoded.set(content, tree);
  }
  return tree;
}

function once(content: ServerContent): ReadableStream<Uint8Array> {
  return new ReadableStream({
    start(controller) {
      // One chunk: the decoder reads every row in a single pass, so once the
      // root is ready, everything in it is ready too.
      controller.enqueue(new TextEncoder().encode(content.flight));
      if (content.open === undefined) controller.close();
    },
  });
}

/** Decode the first page's content. If it has slow parts, those go to `rows`. */
export function decodeDocument(contents: ServerContent[]): { trees: Tree[]; rows: Rows | undefined } {
  const open = contents.filter((content) => content.open !== undefined && !content.stored && !refusal(content));
  const rows = open.length > 0 ? new Rows() : undefined;
  if (rows) {
    const trees = new Map<number, Tree>(); // One content can be in two props.
    for (const content of open) {
      const number = content.open!;
      let tree = trees.get(number);
      if (tree === undefined) {
        rows.add([number, content.flight]);
        trees.set(number, (tree = read(rows.stream(number))));
      }
      decoded.set(content, tree);
      followed.add(content);
    }
  }
  return { trees: contents.map(decode), rows };
}

/** One request brings the slow parts of all content of one response. */
type Request = {
  rows: Rows;
  trees: Map<string, Tree>;
  users: number;
  abort: AbortController;
  /** The rows continue what the content itself holds. Otherwise they repeat it. */
  continues: boolean;
  /** Call it when a page shows the content. Until then it waits for one. */
  found?: () => void;
};
/** By the `id` that content of the same response shares. */
const requests = new Map<string, Request>();

/**
 * Ask for open content again, this time with its slow parts. `ended` settles
 * when all of it has arrived, or will not. `leave` when it is no longer needed.
 * `hold` keeps the request for one more user, and returns that one's `leave`.
 */
export function requestTree(
  content: ServerContent,
  props: Record<string, unknown>,
  version: string | null,
): { tree: Tree; ended: Promise<void>; leave: () => void; hold: () => () => void } {
  const id = content.id!;
  // Rust labels each content with the name of its prop, the first one if it is
  // in several.
  const same = (value: unknown) => isServerContent(value) && value.id === id && value.open === content.open;
  const prop = Object.keys(props).find((key) => same(props[key]));
  if (prop === undefined) {
    const failed = Promise.reject<never>(new Error('The slow parts of this server content cannot be asked for: it is not a top-level prop of the page.'));
    failed.catch(() => {});
    return { tree: failed, ended: failed, leave: () => {}, hold: () => () => {} };
  }

  const name = nameOf(prop);
  let request = requests.get(id);
  if (request === undefined) {
    const created: Request = { rows: new Rows(), trees: new Map(), users: 0, abort: new AbortController(), continues: false };
    requests.set(id, (request = created));
    // In a moment: React's strict mode asks, leaves, and asks again.
    queueMicrotask(() => {
      if (created.users > 0) void requestRows(created.rows, content, version, created.abort.signal, slotOf(prop));
    });
  }
  const { rows, trees } = request;
  let tree = trees.get(name);
  if (tree === undefined) {
    const stream = rows.stream(name);
    trees.set(name, (tree = read(request.continues ? after(content.flight, stream) : stream)));
  }
  const joined = request;
  const hold = () => use(id, joined);
  const leave = hold();
  request.found?.();
  return { tree, ended: rows.ended(name), leave, hold };
}

/** `stream` with `first` in front of it. That is read even if `stream` has failed. */
function after(first: string, stream: ReadableStream<Uint8Array>): ReadableStream<Uint8Array> {
  const rows = stream.getReader();
  return new ReadableStream({
    start: (joined) => joined.enqueue(new TextEncoder().encode(first)),
    pull: async (joined) => {
      const { done, value } = await rows.read();
      if (done) joined.close();
      else joined.enqueue(value);
    },
    cancel: (reason) => rows.cancel(reason),
  });
}

/** One more user of a request. Without any, it is stopped. Returns how to leave. */
function use(id: string, request: Request): () => void {
  request.users++;
  return () => {
    request.users--;
    // In a moment: another user may be about to take over.
    setTimeout(() => {
      if (request.users > 0) return;
      request.abort.abort();
      if (requests.get(id) === request) requests.delete(id);
    });
  };
}

/** Longer than Inertia keeps a page that it fetched in advance, by default. */
const UNUSED = 60_000;

/**
 * The slow parts of the content with this `id` come in the same answer as the page,
 * so they need no request. If the page is never shown, they are given up.
 */
export function slowPartsFrom(lines: AsyncIterable<string>, id: string, abort: AbortController): void {
  const request: Request = { rows: new Rows(), trees: new Map(), users: 0, abort, continues: true };
  requests.set(id, request);
  void addLines(request.rows, lines, abort.signal);
  const leave = use(id, request);
  const unused = setTimeout(leave, UNUSED);
  request.found = () => {
    delete request.found;
    clearTimeout(unused);
    leave();
  };
}

/** Settles when all slow parts of a page have arrived, or will not. */
export async function slowPartsArrived(props: Record<string, unknown>, version: string | null): Promise<void> {
  const joined = Object.values(props)
    .filter(isServerContent)
    .filter(needsRequest)
    .map((content) => requestTree(content, props, version));
  await Promise.allSettled(joined.map(({ ended }) => ended));
  joined.forEach(({ leave }) => leave());
}

/** A rejected promise for content that these scripts cannot show. */
function refusal({ $rsc, flight, build, dev }: ServerContent): Promise<never> | undefined {
  let reason: string;
  if ($rsc !== FORMAT || typeof flight !== 'string') {
    reason = `This server content has format ${String($rsc)}, but the inertia-rsc npm package reads format ${FORMAT}. Use the same version of the Rust crate and the npm package.`;
  } else if (scripts.build === undefined) {
    reason = 'Add `inertiaRsc()` from `inertia-rsc/vite` to the plugins in vite.config.ts.';
  } else if (dev !== scripts.dev) {
    const [rust, js] = dev ? ['development', 'production'] : ['production', 'development'];
    reason = `Rust wrote this server content for React's ${rust} build, but these scripts have its ${js} build. Rust looks for the file public/hot to know if Vite's dev server is running.`;
  } else if (!dev && build !== scripts.build) {
    // While you develop, Vite sees a new component before Rust is compiled again.
    if (loadAgain(build)) return new Promise(() => {});
    reason = `The Rust binary and these scripts were built with different client components (build ${build} and build ${scripts.build}). Build and deploy both from the same files.`;
  } else {
    return undefined;
  }
  const error = new Error(reason);
  // As React marks a promise that it has read: `isReady` in rsc.tsx looks at this.
  const failed = Object.assign(Promise.reject<never>(error), { status: 'rejected', reason: error });
  failed.catch(() => {}); // Reported by <Rsc>, when it is shown.
  return failed;
}

/** The browser is already leaving this page. */
let leaving = false;

/** Fetch newer scripts, once for each pair of builds: if it does not help, it never will. */
function loadAgain(build: string): boolean {
  if (leaving) return true;
  if (typeof document === 'undefined') return false;
  const key = 'inertia-rsc:loaded-again';
  const mark = `${build} ${scripts.build}`;
  try {
    const tried = sessionStorage.getItem(key)?.split(',') ?? [];
    if (tried.includes(mark)) return false;
    sessionStorage.setItem(key, [...tried, mark].join());
  } catch {
    return false; // No storage, no way to know whether it was tried.
  }
  leaving = true;
  location.reload();
  return true;
}
