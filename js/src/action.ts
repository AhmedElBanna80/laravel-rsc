// What client components import, by way of the files in `resources/js/server`.
//
// Keep it free of imports from the rest of this package, which imports the client
// components: they may be loaded before it is ready.

import { ARGS, encode, query } from './arguments.js';

type CallServer = (id: string, args: unknown[]) => Promise<unknown>;
let callServer: CallServer = () =>
  Promise.reject(new Error('Start the app with `mountWithServerContent` from `inertia-rsc`, so that actions can be called.'));

export function connect(call: CallServer): void {
  callServer = call;
}

/**
 * A Rust function marked `#[action]`, as a function to call or to give to a form.
 * The files in `resources/js/server` use this. Import from those.
 */
export function serverAction<Action extends (...args: never[]) => Promise<unknown>>(id: string): Action {
  return (typeof document === 'undefined' ? inNode(id, []) : (...args: unknown[]) => callServer(id, args)) as unknown as Action;
}

/**
 * In Node a function can also tell React how to write a form that works without a
 * script. React asks at once, so the bound arguments must be known by then, and a
 * native `bind` hides them.
 */
export function inNode(id: string, bound: unknown[]): (...args: unknown[]) => Promise<unknown> {
  return Object.defineProperties((...args: unknown[]) => callServer(id, [...bound, ...args]), {
    // `configurable`, or registry.ts could not keep React from replacing them.
    bind: { configurable: true, value: (_: unknown, ...more: unknown[]) => inNode(id, [...bound, ...more]) },
    $$FORM_ACTION: { configurable: true, value: () => formFields(id, bound) },
  });
}

let forms = 0;

/** React's `ReactCustomFormAction`. When this throws, the form needs a script. */
function formFields(id: string, bound: unknown[]) {
  const data = new FormData();
  let action = `?${query(id)}`;
  if (bound.length > 0) {
    const args = encode(bound, () => {
      throw new Error('A form cannot be bound to a server action.');
    });
    // A button in the form can have an action too, with arguments of its own.
    forms = (forms + 1) % 1_000_000;
    action += `&_rsc_args=${forms}`;
    data.append(`${ARGS}:${forms}`, JSON.stringify(args));
  }
  // With `null` React leaves out `data` too. A field without a name is not sent.
  return { name: '', action, method: 'POST', encType: 'multipart/form-data', data };
}

/** Why a call to a server action failed. */
export class ActionError extends Error {
  override readonly name = 'ActionError';
  constructor(
    message: string,
    /** The HTTP status of the answer. */
    readonly status: number,
    /** Messages by field, when Laravel's validation refused the input. */
    readonly errors: Record<string, string[]> | undefined,
  ) {
    super(message);
  }
}
