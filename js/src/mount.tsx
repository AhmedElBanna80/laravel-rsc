import type { ReactElement } from 'react';
import { createRoot, hydrateRoot } from 'react-dom/client';

import { setVersion } from './actions.js';
import { decodeDocument, isServerContent } from './decoder.js';
import { extendClient } from './http.js';
import { followDocument } from './rows.js';

type PageProps = Record<string, unknown>;

/**
 * Start the app in the browser. Use it as `createInertiaApp`'s `setup`, in
 * place of `hydrateRoot` or `createRoot`.
 */
export async function mountWithServerContent(
  el: HTMLElement,
  app: ReactElement,
  props: { initialPage: { props: PageProps; version?: string | null } },
): Promise<void> {
  setVersion(props.initialPage.version ?? null);
  const contents = Object.values(props.initialPage.props).filter(isServerContent);
  extendClient();
  const { trees, rows } = decodeDocument(contents);
  if (rows) followDocument(rows);
  await Promise.allSettled(trees);
  // Take over the HTML Node rendered. Without it (server rendering is off, or
  // the Node process is down) the page is rendered here instead.
  if (!el.hasChildNodes()) return createRoot(el).render(app);
  const streams = contents.some((content) => content.open !== undefined);
  hydrateRoot(el, app, streams ? { onRecoverableError } : {});
}

/**
 * When Node cannot go on with the slow parts, it leaves them to the browser, and
 * React reports each as "not finished on the server". The browser has them, so the
 * report is dropped on pages with slow parts.
 *
 * In production React uses the same number, 419, for a client component that
 * failed in Node. That report is lost as well; Node has logged the error.
 */
function onRecoverableError(error: unknown): void {
  const message = error instanceof Error ? error.message : String(error);
  if (/#419\b|could not finish this Suspense boundary|does not support Suspense/.test(message)) return;
  reportError(error);
}
