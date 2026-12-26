// React's decoder in the browser. For Node, the Vite plugin puts flight-node.ts in
// its place.

import type { ReactNode } from 'react';
import FlightClient from 'react-server-dom-webpack/client.browser';

import { callServer } from './actions.js';

export const read = (stream: ReadableStream<Uint8Array>): PromiseLike<ReactNode> =>
  FlightClient.createFromReadableStream<ReactNode>(stream, { callServer });
