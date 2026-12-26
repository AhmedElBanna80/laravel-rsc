// The client components a server component may name.
//
// React's decoder for server content (react-server-dom-webpack) finds client
// components through webpack's runtime globals. This file provides stand-ins
// for those globals, backed by a name -> component map. It must be evaluated
// before the decoder is imported; decoder.ts sees to that.
//
// Adapted from rust-rsc's npm package (MIT OR Apache-2.0, LICENSE-rust-rsc).

import type { ComponentType } from 'react';

type Loader = () => Promise<unknown>;
type LazyClient = { load: Loader };
type Entry = ComponentType<any> | LazyClient;
type Tracked = Promise<unknown> & { status?: string; value?: unknown };

const entries = new Map<string, Entry>();
const modules = new Map<string, Tracked>();

/** Load a client component's code only when the server first renders it. */
export function lazyClient(load: Loader): LazyClient {
  return { load };
}

/** Declare the client components. The keys are the tag names used in `.rsx` files. */
export function registerClientComponents(components: Record<string, Entry>): void {
  for (const [name, entry] of Object.entries(components)) {
    entries.set(name, entry);
    modules.delete(name);
  }
}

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
    const entry = entries.get(name);
    if (entry === undefined) {
      const known = [...entries.keys()].join(', ') || 'none';
      return Promise.reject(
        new Error(`The server rendered client component "${name}", but it is not registered. Registered: ${known}.`),
      );
    }
    found = typeof entry === 'object' && 'load' in entry ? (entry.load() as Tracked) : fulfilled({ default: entry });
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
