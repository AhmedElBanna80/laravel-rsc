// `<Script src strategy>`, like `next/script`. Built in for `.rsx` files, and client
// components can import it.

import { useContext, useEffect, useRef, type ReactNode } from 'react';
import { preinit } from 'react-dom';

import { NoncePlace } from './server-inserted.js';

export type ScriptProps = {
  /** Its address. Without one, the code is the child: `<Script id="stats">{code}</Script>`. */
  src?: string;
  /** Needed for code without an address, which runs once for each `id`. */
  id?: string;
  /**
   * `afterInteractive`: when the page works, which is the default. `lazyOnload`: when the browser
   * has nothing else to do. `beforeInteractive`: in the first HTML, before the app's scripts.
   */
  strategy?: 'beforeInteractive' | 'afterInteractive' | 'lazyOnload';
  type?: string;
  integrity?: string;
  crossOrigin?: string;
  children?: ReactNode;
  /** In a client component: after the script has run, once. */
  onLoad?: () => void;
  /** In a client component: after the script has run, and each time that this is on a new page. */
  onReady?: () => void;
  onError?: (error: unknown) => void;
};

/** One of each, for as long as the document lives. */
const loaded = new Map<string, Promise<void>>();

export default function Script(props: ScriptProps): null {
  const { src, strategy = 'afterInteractive', integrity, crossOrigin } = props;
  const nonce = useContext(NoncePlace);
  if (typeof document === 'undefined' && strategy === 'beforeInteractive' && src !== undefined) {
    preinit(src, { as: 'script', ...(nonce && { nonce }), ...(integrity && { integrity }), ...(crossOrigin && { crossOrigin: crossOrigin as '' }) });
  }
  const latest = useRef(props);
  useEffect(() => void (latest.current = props));
  useEffect(() => {
    let current = true;
    const start = () => {
      const known = keyOf(props);
      const isNew = !loaded.has(known);
      const ready = loaded.get(known) ?? load(props);
      loaded.set(known, ready);
      ready.then(
        () => {
          if (isNew) latest.current.onLoad?.();
          if (current) latest.current.onReady?.();
        },
        (error: unknown) => {
          loaded.delete(known); // Another page may try again.
          if (current) latest.current.onError?.(error);
        },
      );
    };
    if (strategy === 'lazyOnload') whenIdle(() => current && start());
    else start();
    return () => void (current = false);
  }, [src, props.id]);
  return null;
}

function keyOf({ src, id }: ScriptProps): string {
  const key = src ?? id;
  if (key === undefined) throw new Error('<Script> needs a `src`, or an `id` for the code that is its child.');
  return key;
}

function whenIdle(run: () => void): void {
  const idle = () => (typeof requestIdleCallback === 'function' ? requestIdleCallback(run) : setTimeout(run, 1));
  if (document.readyState === 'complete') idle();
  else addEventListener('load', idle, { once: true });
}

function load({ src, id, type, integrity, crossOrigin, children }: ScriptProps): Promise<void> {
  const url = src === undefined ? undefined : new URL(src, document.baseURI).href;
  // Written in the HTML. It is `async`, and may still have to run.
  const there = [...document.scripts].find((script) => (url ? script.src === url : script.id === id));
  if (there) return document.readyState === 'complete' ? Promise.resolve() : new Promise((resolve) => addEventListener('load', () => resolve(), { once: true }));
  return new Promise((resolve, reject) => {
    const script = document.createElement('script');
    if (id) script.id = id;
    if (type) script.type = type;
    if (integrity) script.integrity = integrity;
    if (crossOrigin !== undefined) script.crossOrigin = crossOrigin;
    // The one that the page's own scripts have. An attribute does not show it, the property does.
    const nonce = document.querySelector<HTMLScriptElement>('script[nonce]')?.nonce;
    if (nonce) script.nonce = nonce;
    if (url === undefined) {
      script.text = [children].flat(9).filter((part) => typeof part === 'string' || typeof part === 'number').join('');
    } else {
      script.onload = () => resolve();
      script.onerror = () => {
        script.remove();
        reject(new Error(`The script ${url} could not be loaded.`));
      };
      script.src = url;
    }
    document.body.append(script);
    if (url === undefined) resolve();
  });
}
