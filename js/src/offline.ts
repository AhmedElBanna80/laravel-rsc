// The connection is gone: visits and actions wait, and go on when it is back, like
// `useOffline` in Next.js. Client components import this file, so it has no imports from the
// rest of this package.

import { useSyncExternalStore } from 'react';

/** The plugin's option `offline`. */
let enabled = false;
let offline = false;
const listeners = new Set<() => void>();
/** While the connection is gone: settles when it is back. */
let back: Promise<void> | undefined;

const onChange = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};
function set(value: boolean): void {
  if (offline === value) return;
  offline = value;
  listeners.forEach((listener) => listener());
}

/** Is the connection gone? Always `false` without `offline: true` in vite.config.ts. */
export const useOffline = (): boolean => useSyncExternalStore(onChange, () => offline, () => false);

export function watchConnection(): void {
  if (enabled) return;
  enabled = true;
  addEventListener('offline', () => void isBack());
  // It may have gone while the scripts of the page were on their way.
  if (!navigator.onLine) void isBack();
}

/** Between two checks, as in Next.js. The last one is repeated. */
const DELAYS = [500, 1000, 2000, 3000];

/**
 * After a request that failed: waits for the connection, or says `false` when that was not the
 * reason, for example because another site may not be asked. Such a request would fail forever.
 */
async function wasGone(): Promise<boolean> {
  if (!offline && (await isReachable())) return false;
  await isBack();
  return true;
}

/** Settles when the server can be reached. */
function isBack(): Promise<void> {
  set(true);
  back ??= (async () => {
    for (let at = 0; !(await isReachable()); at++) await pause(DELAYS[Math.min(at, DELAYS.length - 1)]!);
    back = undefined;
    set(false);
  })();
  return back;
}

const pause = (time: number) =>
  new Promise<void>((resolve) => {
    const go = () => {
      clearTimeout(timer);
      removeEventListener('online', go);
      resolve();
    };
    const timer = setTimeout(go, time);
    addEventListener('online', go);
  });

/**
 * Any answer will do. Without a connection the browser fails at once, but a busy computer can take
 * longer to say so. Then what the browser knows decides. It can be wrong about a server on
 * this computer or nearby, so that one gets more time to answer.
 */
async function isReachable(): Promise<boolean> {
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), navigator.onLine ? 200 : 5000);
  try {
    await fetch(`${location.origin}/favicon.ico`, { method: 'HEAD', cache: 'no-store', signal: abort.signal });
    return true;
  } catch {
    return abort.signal.aborted && navigator.onLine;
  } finally {
    clearTimeout(timer);
  }
}

/**
 * Safari and Firefox stop the requests of a page that is left, and report that as a failure of the
 * network. Such a page must not show an error in its last moment. If it is still there after
 * `patience` milliseconds, because the visitor stayed, the failure was real.
 */
export async function unlessLeaving<T>(work: () => Promise<T>, patience = 5000): Promise<T> {
  let leaving = false;
  const leave = () => void (leaving = true);
  globalThis.addEventListener?.('beforeunload', leave);
  try {
    return await work();
  } catch (error) {
    if (leaving) await new Promise((resolve) => setTimeout(resolve, patience));
    throw error;
  } finally {
    // Not for longer than the request: it can keep a page out of the cache for going back.
    globalThis.removeEventListener?.('beforeunload', leave);
  }
}

/**
 * Sends a request, and again when it failed because the connection was gone. A failure of
 * the network is a `TypeError`, whatever the browser calls it.
 */
export async function whenOnline<T>(send: () => Promise<T>, signal?: AbortSignal): Promise<T> {
  for (;;) {
    if (offline) await abortable(isBack(), signal);
    try {
      return await unlessLeaving(send);
    } catch (error) {
      if (!enabled || signal?.aborted || !(error instanceof TypeError)) throw error;
      if (!(await abortable(wasGone(), signal))) throw error;
    }
  }
}

function abortable<T>(wait: Promise<T>, signal?: AbortSignal): Promise<T> {
  if (!signal) return wait;
  return new Promise((resolve, reject) => {
    const stop = () => reject(signal.reason);
    if (signal.aborted) return stop();
    signal.addEventListener('abort', stop, { once: true });
    void wait.then((value) => {
      signal.removeEventListener('abort', stop);
      resolve(value);
    });
  });
}
