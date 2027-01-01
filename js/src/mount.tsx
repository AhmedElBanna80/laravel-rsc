import type { ComponentType } from 'react';
import { router } from '@inertiajs/react';
import { createRoot, hydrateRoot } from 'react-dom/client';

import { setVersion } from './actions.js';
import { seen } from './cdn.js';
import { seenFile } from './files.js';
import * as scripts from './clients.js';
import { decodeDocument, isServerContent } from './decoder.js';
import { holdingHead } from './head.js';
import { extendClient } from './http.js';
import { watchConnection } from './offline.js';
import { forgetPages, keeping } from './pages.js';
import { followDocument } from './rows.js';
import { forgetShells } from './shells.js';
import { isOutdated } from './long-list.js';
import { livePropsOf, open, type PageData } from './slot-state.js';

type Hot = { on: (event: string, listener: () => void) => void };
// Vite looks for these very words.
const hot = (import.meta as { hot?: Hot }).hot;

type AppProps = { initialPage: { props: Record<string, unknown>; version?: string | null } };
/** What `createInertiaApp` gives to `setup`. */
export type Setup<Props extends AppProps> = { el: HTMLElement | null; App: ComponentType<Props>; props: Props };

/**
 * Start the app in the browser, in place of `hydrateRoot` or `createRoot`:
 *
 *     createInertiaApp({ resolve, setup: mountWithServerContent });
 *
 * To put something around the app, give it another `App`, and do the same in `ssr.tsx`.
 */
export function mountWithServerContent<Props extends AppProps>(options: Setup<Props>): void {
  // Inertia's type for `setup` allows no promise when `resolve` is left to its Vite plugin.
  mount(options).catch(reportError);
}

async function mount<Props extends AppProps>({ el, App, props }: Setup<Props>): Promise<void> {
  if (el === null) throw new Error("The page has no element for Inertia's app.");
  // `404.html` of a site that `export_pages` wrote. It may have no server content. A host gives it for any address, which
  // stays in the address bar, as in Next.js: the page itself was made at `/404`.
  const files = document.querySelector<HTMLMetaElement>('meta[name=inertia-rsc-files]');
  // `//old/page` alone would be a page of the host `old`.
  if (files) props = { ...props, initialPage: { ...props.initialPage, url: location.pathname.replace(/^\/\//, '/.//') + location.search } };
  const app = <App {...keeping(el.hasChildNodes() ? holdingHead(props) : props)} />;
  setVersion(props.initialPage.version ?? null);
  const contents = Object.values(props.initialPage.props).filter(isServerContent);
  contents.forEach(seen);
  contents.forEach(seenFile);
  if (files) seenFile({ as_file: true, files_under: files.content });
  extendClient();
  if (scripts.offline) watchConnection();
  // It may have signed someone in or out.
  router.on('finish', ({ detail: { visit } }: { detail: { visit: { method: string } } }) => {
    if (visit.method === 'get') return;
    forgetShells();
    forgetPages();
  });
  // Before anything else hears of it, such as actions.ts, which may ask for the page again.
  router.on('navigate', ({ detail: { page, type } }: { detail: { page: unknown; type?: string } }) => {
    open.show(page as PageData);
    // The browser's history has what follows changes as it was, and nobody has listened since.
    // After an action, actions.ts asks for the whole page.
    const live = livePropsOf(page as PageData);
    if (type === 'history' && live.length > 0 && !isOutdated((page as PageData).url)) router.reload({ only: live, preserveErrors: true });
  });
  // The dev server has built the Rust app again: see rust.ts.
  hot?.on('inertia-rsc:rust', () => {
    // The message of a build that failed. Vite itself would load the document again.
    document.querySelectorAll('vite-error-overlay').forEach((overlay) => overlay.remove());
    router.reload();
  });
  const { trees, rows } = decodeDocument(contents);
  if (rows) followDocument(rows);
  await Promise.allSettled(trees);
  // Take over the HTML Node rendered. Without it (server rendering is off, or
  // the Node process is down) the page is rendered here instead.
  if (!el.hasChildNodes()) {
    if (scripts.dev && contents.length > 0) console.info('inertia-rsc: this page arrived without HTML from the server. `npx inertia-rsc doctor` tells why.');
    return createRoot(el).render(app);
  }
  const streams = contents.some((content) => content.open !== undefined);
  if (scripts.dev && streams) {
    const letters = el.innerText.replace(/\s/g, '').length;
    if (letters <= SAFARI_DRAWS_AFTER) console.info(`inertia-rsc: Safari shows nothing of this page until all of it has arrived and its scripts have loaded, because it starts with only ${letters} letters. With more than ${SAFARI_DRAWS_AFTER} it shows the page and its fallbacks at once.`);
  }
  hydrateRoot(el, app, streams ? { onRecoverableError } : {});
}

/** Measured in WebKit: visible letters, without spaces, in what has arrived of a page. */
const SAFARI_DRAWS_AFTER = 200;

/**
 * When Node cannot go on with the slow parts, it leaves them to the browser, and
 * React reports each as "not finished on the server". The browser has them, so the
 * report is dropped on pages with slow parts.
 *
 * In production React uses the same number, 419, for a client component that
 * failed in Node. That report is lost as well; Node has logged the error.
 */
function onRecoverableError(error: unknown): void {
  // Not a failure: a component sent the visitor to another page.
  if ((error as { digest?: string }).digest?.startsWith('REDIRECT-') || (error as { cause?: { digest?: string } }).cause?.digest?.startsWith('REDIRECT-')) return;
  const message = error instanceof Error ? error.message : String(error);
  if (/#419\b|could not finish this Suspense boundary|does not support Suspense/.test(message)) return;
  reportError(error);
}
