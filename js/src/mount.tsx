import type { ReactElement } from 'react';
import { createRoot, hydrateRoot } from 'react-dom/client';

import { decode, isServerContent } from './decoder.js';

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
  props: { initialPage: { props: PageProps } },
): Promise<void> {
  await preloadServerContent(props.initialPage.props);
  // Take over the HTML Node rendered. Without it (server rendering is off, or
  // the Node process is down) the page is rendered here instead.
  if (el.hasChildNodes()) hydrateRoot(el, app);
  else createRoot(el).render(app);
}
