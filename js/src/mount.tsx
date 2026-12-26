import type { ReactElement } from 'react';
import { createRoot, hydrateRoot } from 'react-dom/client';

import { setVersion } from './actions.js';
import { decode, decodeDocument, isServerContent } from './decoder.js';

type PageProps = Record<string, unknown>;

/**
 * Decode a page's server content before React renders it. Call it in `ssr.tsx`
 * before `createInertiaApp`, because Node renders in one pass and cannot wait.
 * Content that cannot be decoded is reported later, by `<Rsc>`.
 */
export async function preloadServerContent(props: PageProps): Promise<void> {
  await Promise.allSettled(Object.values(props).filter(isServerContent).map(decode));
}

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
  await Promise.allSettled(decodeDocument(contents));
  // Take over the HTML Node rendered. Without it (server rendering is off, or
  // the Node process is down) the page is rendered here instead.
  if (!el.hasChildNodes()) return createRoot(el).render(app);
  const streams = contents.some((content) => content.open !== undefined);
  hydrateRoot(el, app, streams ? { onRecoverableError } : {});
}

/**
 * Node renders in one pass, so it hands over each slow part as "not finished on
 * the server", and React reports every such part. Here that is expected, so the
 * report is dropped on pages with slow parts.
 *
 * In production React uses the same number, 419, for a client component that
 * failed in Node. That report is lost as well; the development build has it.
 */
function onRecoverableError(error: unknown): void {
  const message = error instanceof Error ? error.message : String(error);
  if (/#419\b|could not finish this Suspense boundary|does not support Suspense/.test(message)) return;
  reportError(error);
}
