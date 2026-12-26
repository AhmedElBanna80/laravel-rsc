// React's decoder in Node. Unlike the one for browsers, it lets us make the
// functions for server actions, so that forms work without a script.

import type { ReactNode } from 'react';
import FlightClient from 'react-server-dom-webpack/client.edge';

import { FUNCTION } from './registry.js';

const serverConsumerManifest = {
  moduleMap: null,
  moduleLoading: null,
  // For any id: a module that is the function itself. See registry.ts.
  serverModuleMap: new Proxy({}, { get: (_, id) => ({ id: FUNCTION + String(id), chunks: [], name: '*' }) }),
};

export const read = (stream: ReadableStream<Uint8Array>): PromiseLike<ReactNode> =>
  FlightClient.createFromReadableStream<ReactNode>(stream, { serverConsumerManifest });
