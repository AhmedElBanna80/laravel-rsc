// The only file that touches React's decoder and its internals.

import './registry.js'; // First: installs the globals the decoder reads when it loads.

import type { ReactNode } from 'react';
import FlightClient from 'react-server-dom-webpack/client.browser';

import { callServer } from './actions.js';
import { followDocument, requestRows, Rows } from './rows.js';

/** An Inertia prop made by `rsc.render(...)` in Rust. Show it with `<Rsc>`. */
export type ServerContent = {
  /** Marks the value as server content. The number is the format version. */
  readonly $rsc: number;
  readonly build: string;
  readonly dev: boolean;
  /** The request it answers: path and query. */
  readonly url: string;
  readonly flight: string;
  /** Slow parts are still to come, under this number. */
  readonly open?: number;
  /** With `open`: different in each response, so that Inertia sees a new prop. */
  readonly id?: string;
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
    tree = formatError(content) ?? read(once(content));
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

/** Decode the first page's content. Slow parts are added as the document arrives. */
export function decodeDocument(contents: ServerContent[]): Tree[] {
  const open = contents.filter((content) => content.open !== undefined && !formatError(content));
  if (open.length > 0) {
    const rows = new Rows();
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
    followDocument(rows);
  }
  return contents.map(decode);
}

/** One request brings the slow parts of all content of one response. */
type Request = { rows: Rows; trees: Map<string, Tree>; users: number; abort: AbortController };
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
  const name = Object.keys(props).find((key) => same(props[key]));
  if (name === undefined) {
    const failed = Promise.reject<never>(new Error('The slow parts of this server content cannot be asked for: it is not a top-level prop of the page.'));
    failed.catch(() => {});
    return { tree: failed, ended: failed, leave: () => {}, hold: () => () => {} };
  }

  let request = requests.get(id);
  if (request === undefined) {
    const created: Request = { rows: new Rows(), trees: new Map(), users: 0, abort: new AbortController() };
    requests.set(id, (request = created));
    // In a moment: React's strict mode asks, leaves, and asks again.
    queueMicrotask(() => {
      if (created.users > 0) void requestRows(created.rows, content.url, version, created.abort.signal);
    });
  }
  const { rows, trees } = request;
  let tree = trees.get(name);
  if (tree === undefined) trees.set(name, (tree = read(rows.stream(name))));
  const joined = request;
  const hold = () => {
    joined.users++;
    return () => {
      joined.users--;
      // In a moment: another user may be about to take over.
      setTimeout(() => {
        if (joined.users > 0) return;
        joined.abort.abort();
        if (requests.get(id) === joined) requests.delete(id);
      });
    };
  };
  return { tree, ended: rows.ended(name), leave: hold(), hold };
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

const read = (stream: ReadableStream<Uint8Array>): Tree => FlightClient.createFromReadableStream<ReactNode>(stream, { callServer });

function formatError(content: ServerContent): Promise<never> | undefined {
  if (content.$rsc === FORMAT && typeof content.flight === 'string') return undefined;
  const error = new Error(
    `This server content has format ${String(content.$rsc)}, but the inertia-rsc npm package reads format ${FORMAT}. Use the same version of the Rust crate and the npm package.`,
  );
  const failed = Promise.reject<never>(error);
  failed.catch(() => {}); // Reported by <Rsc>, when it is shown.
  return failed;
}
