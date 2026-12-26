// What client components import, by way of the files in `resources/js/server`.
//
// Keep it free of imports. This package imports the client components, so they
// may be loaded before the rest of it is ready.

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
  return ((...args: unknown[]) => callServer(id, args)) as unknown as Action;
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
