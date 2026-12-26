// PROTOTYPE. Turns the server component output that Rust put in an Inertia prop
// into React elements, in the browser and in Inertia's Node SSR process.

import './clients'; // First: installs the globals the decoder reads when it loads.

import { use, type ReactNode } from 'react';
import FlightClient from 'react-server-dom-webpack/client.browser';

/** The shape of the prop Rust sends: `content => json!({ "flight": ... })`. */
export type ServerContent = { flight: string };

const decoded = new Map<string, PromiseLike<ReactNode>>();
const KEEP = 8;

function decode(flight: string): PromiseLike<ReactNode> {
  let tree = decoded.get(flight);
  if (tree === undefined) {
    const bytes = new TextEncoder().encode(flight);
    const stream = new ReadableStream<Uint8Array>({
      start(controller) {
        // One chunk: the decoder processes every row in a single pass, so once
        // the root is ready, the Suspense content after it is ready too.
        controller.enqueue(bytes);
        controller.close();
      },
    });
    tree = FlightClient.createFromReadableStream<ReactNode>(stream);
    decoded.set(flight, tree);
    if (decoded.size > KEEP) decoded.delete(decoded.keys().next().value!);
  }
  return tree;
}

function isServerContent(value: unknown): value is ServerContent {
  return typeof value === 'object' && value !== null && typeof (value as ServerContent).flight === 'string';
}

/**
 * Decode every server-content prop of a page before React renders it.
 * Inertia's SSR renders in one synchronous pass (`renderToString`), which
 * cannot wait, so the Node entry awaits this first.
 */
export async function preload(props: Record<string, unknown>): Promise<void> {
  await Promise.all(
    Object.values(props)
      .filter(isServerContent)
      .map((content) => decode(content.flight)),
  );
}

/** Renders server content. `use` returns at once when `preload` already ran. */
export function Rsc({ content }: { content: ServerContent }): ReactNode {
  return use(decode(content.flight));
}
