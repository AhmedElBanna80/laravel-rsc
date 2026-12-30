// Which page React has put on screen. Inertia says that a visit has finished when it has given the
// page to React, and that may still have to wait, for example until the content is decoded.

let current: unknown;
const listeners = new Set<() => void>();

/** `page`: what `usePage` returns, a new object for each visit. */
export function isOnScreen(page: unknown): void {
  current = page;
  listeners.forEach((listener) => listener());
}

/** Call it when a page is about to be given to React. What it returns settles when that one, or a later one, is on screen. */
export function nextOnScreen(): () => Promise<void> {
  const before = current;
  return () =>
    new Promise((resolve) => {
      const look = () => {
        if (current === before) return;
        listeners.delete(look);
        resolve();
      };
      // An app that gives Inertia's `App` children of its own does not tell.
      if (before === undefined) return resolve();
      listeners.add(look);
      look();
    });
}
