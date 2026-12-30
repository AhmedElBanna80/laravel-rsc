// Lists that grow while the visitor scrolls: `<Link whenVisible>` and Rust's `LongList`.

/** In the address. The same name is in crates/inertia-rsc/src/long_list.rs. */
const ROWS = 'rows';

/** The address without the number of rows: with more of them it is still the same page. */
export function pageOf(url: string): string {
  const at = url.indexOf('?');
  if (at < 0) return url;
  const rest = url.slice(at + 1).split('&').filter((pair) => pair !== ROWS && !pair.startsWith(`${ROWS}=`));
  return url.slice(0, at) + (rest.length > 0 ? `?${rest.join('&')}` : '');
}

let running = 0;
const listeners = new Set<() => void>();
export function onActions(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}
/** Is an action changing the page? More rows that were asked for before it would come back as they were. */
export const isActing = (): boolean => running > 0;

let ended = 0;
/** How many actions have ended. */
export const endedActions = (): number => ended;
/** Settles when no action is changing the page. */
export const whenIdle = (): Promise<void> =>
  new Promise((resolve) => {
    if (!isActing()) return resolve();
    const leave = onActions(() => {
      if (isActing()) return;
      leave();
      resolve();
    });
  });

export async function acting<T>(work: Promise<T>): Promise<T> {
  const add = (by: number) => {
    running += by;
    listeners.forEach((listener) => listener());
  };
  add(1);
  try {
    return await work;
  } finally {
    ended++;
    add(-1);
  }
}
