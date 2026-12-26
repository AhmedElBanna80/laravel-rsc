// The client components a server component may name.
//
// React's decoder for server content (react-server-dom-webpack) finds client
// components through webpack's runtime globals. This file provides stand-ins
// for those globals, backed by the components that the Vite plugin found. It must be evaluated
// before the decoder is imported; decoder.ts sees to that.
//
// Adapted from rust-rsc's npm package (MIT OR Apache-2.0, LICENSE-rust-rsc).

import { clients } from './clients.js';

type Tracked = Promise<unknown> & { status?: string; value?: unknown };

const modules = new Map<string, Tracked>();

// A component registered directly is handed over as an already-fulfilled
// promise. The decoder checks `status` and then reads `value` without waiting,
// which is what lets Node render the whole tree in one synchronous pass.
function fulfilled(value: unknown): Tracked {
  const promise: Tracked = Promise.resolve(value);
  promise.status = 'fulfilled';
  promise.value = value;
  return promise;
}

function load(name: string): Tracked {
  let found = modules.get(name);
  if (found === undefined) {
    const client = Object.hasOwn(clients, name) ? clients[name] : undefined;
    if (client === undefined) {
      const known = Object.keys(clients).join(', ') || 'none';
      return Promise.reject(
        new Error(`The server rendered client component "${name}", but the scripts do not have it. They have: ${known}. Is \`inertiaRsc()\` in vite.config.ts, with the same folder as in build.rs?`),
      );
    }
    found = typeof client === 'function' ? fulfilled({ default: client() }) : (client.load() as Tracked);
    modules.set(name, found);
    // Its code could not be loaded, perhaps only this once.
    found.catch(() => modules.delete(name));
  }
  return found;
}

const globals = globalThis as unknown as {
  __webpack_require__?: ((id: string) => unknown) & { u: (chunk: string) => string };
  __webpack_chunk_load__?: (chunk: string) => Promise<unknown>;
};

if (globals.__webpack_require__ === undefined) {
  globals.__webpack_require__ = Object.assign((id: string) => load(id), { u: () => '' });
  globals.__webpack_chunk_load__ = () => Promise.resolve();
}
