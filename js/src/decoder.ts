// The only file that touches React's decoder and its internals.

import './registry.js'; // First: installs the globals the decoder reads when it loads.

import type { ReactNode } from 'react';
import FlightClient from 'react-server-dom-webpack/client.browser';

/** An Inertia prop made by `rsc.render(...)` in Rust. Show it with `<Rsc>`. */
export type ServerContent = {
  /** Marks the value as server content. The number is the format version. */
  readonly $rsc: number;
  readonly build: string;
  readonly dev: boolean;
  readonly flight: string;
};

const FORMAT = 1;

export function isServerContent(value: unknown): value is ServerContent {
  return typeof value === 'object' && value !== null && '$rsc' in value;
}

// By object, not by text: nothing is shared between requests in Node, and an
// entry goes away together with the page props that held it.
const decoded = new WeakMap<ServerContent, PromiseLike<ReactNode>>();

export const isDecoded = (content: ServerContent): boolean => decoded.has(content);

/** Turn server content into React elements. A failure is a rejected promise. */
export function decode(content: ServerContent): PromiseLike<ReactNode> {
  let tree = decoded.get(content);
  if (tree === undefined) {
    tree = read(content);
    decoded.set(content, tree);
  }
  return tree;
}

function read(content: ServerContent): PromiseLike<ReactNode> {
  if (content.$rsc !== FORMAT || typeof content.flight !== 'string') {
    return Promise.reject(
      new Error(
        `This server content has format ${String(content.$rsc)}, but the inertia-rsc npm package reads format ${FORMAT}. Use the same version of the Rust crate and the npm package.`,
      ),
    );
  }
  const bytes = new TextEncoder().encode(content.flight);
  const stream = new ReadableStream<Uint8Array>({
    start(controller) {
      // One chunk: the decoder reads every row in a single pass, so once the
      // root is ready, the content of each <Suspense> is ready too.
      controller.enqueue(bytes);
      controller.close();
    },
  });
  return FlightClient.createFromReadableStream<ReactNode>(stream);
}
