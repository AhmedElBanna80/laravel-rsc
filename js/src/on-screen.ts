// Which page React has put on screen. Inertia says that a visit has finished when it has given the
// page to React, and that may still have to wait, for example until the content is decoded.

let current: unknown;
let failures = 0;
const listeners = new Set<() => void>();
/** In milliseconds. For a layout that itself fails, and a failure in an error boundary of the app's own: nobody tells of those. */
const LONGEST = 10_000;

/** `page`: what `usePage` returns, a new object for each visit. */
export function isOnScreen(page: unknown): void {
  current = page;
  listeners.forEach((listener) => listener());
}

/**
 * React could not draw the page, or a part of it. What takes its place is not on screen yet: when the form of an action is in a layout
 * around it, React shows that only after the action has ended.
 */
export function hasFailed(): void {
  failures++;
  listeners.forEach((listener) => listener());
}

/** Call it when a page is about to be given to React. What it returns settles when that one, or a later one, is on screen or has failed. */
export function nextOnScreen(): () => Promise<void> {
  const before = current;
  const failuresBefore = failures;
  return () =>
    new Promise((resolve) => {
      const look = () => {
        if (current === before && failures === failuresBefore) return;
        clearTimeout(limit);
        listeners.delete(look);
        resolve();
      };
      // An app that gives Inertia's `App` children of its own does not tell.
      if (before === undefined) return resolve();
      const limit = setTimeout(() => {
        listeners.delete(look);
        resolve();
      }, LONGEST);
      listeners.add(look);
      look();
    });
}
