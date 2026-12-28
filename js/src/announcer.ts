// Tells people who use a screen reader that they are on another page, like the route announcer
// of Next.js: the browser itself only does that when it loads a document.

import { router } from '@inertiajs/react';

type Names = { title: string; headings: string[] };

/** Safari has `checkVisibility` since 17.4. */
const isVisible = (element: Element): boolean => (typeof element.checkVisibility === 'function' ? element.checkVisibility() : element.getClientRects().length > 0);

/** Pages that are kept are still in the document, but hidden. */
const names = (): Names => ({
  title: document.title.trim(),
  headings: [...document.querySelectorAll('h1')].filter(isVisible).map((heading) => heading.textContent.trim()).filter(Boolean),
});

let address: { path: string; query: string } | undefined;
/** What the page that the visitor leaves was called. */
let before: Names;
let region: HTMLElement;
let timer: ReturnType<typeof setTimeout> | undefined;

/** Inertia puts the title in the document after the page. A heading must not be faster. */
const FOR_THE_TITLE = 100;
/** Some of it may still be on its way. */
const AT_LAST = 1_000;

/** The page at `url` is on screen. */
export function arrivedAt(url: string): void {
  const { pathname: path, search: query } = new URL(url, location.href);
  if (address === undefined) start();
  else if (address.path === path && address.query === query) return;
  else follow(path, address.path !== path);
  address = { path, query };
}

function start(): void {
  // Out of reach of the app's CSS, and out of sight: `display: none` would silence it.
  const host = document.createElement('rsc-announcer');
  host.style.cssText = 'position:absolute';
  region = document.createElement('div');
  region.setAttribute('aria-live', 'assertive');
  region.setAttribute('role', 'alert');
  region.style.cssText = 'position:absolute;border:0;height:1px;margin:-1px;padding:0;width:1px;clip-path:inset(50%);overflow:hidden;white-space:nowrap';
  host.attachShadow({ mode: 'open' }).append(region);
  document.body.append(host);
  const remember = () => void (before = names());
  remember();
  router.on('before', remember);
  addEventListener('popstate', remember, { capture: true });
}

function follow(path: string, elsewhere: boolean): void {
  clearTimeout(timer);
  region.textContent = ''; // The next page may have the same name.
  const left = before;
  const since = performance.now();
  const look = () => {
    const now = names();
    const waited = performance.now() - since;
    let name = now.title !== left.title ? now.title : '';
    // Without a title of its own, a page still has that of the one before it.
    if (!name && waited >= FOR_THE_TITLE) name = now.headings.find((heading) => !left.headings.includes(heading)) ?? '';
    if (!name && waited < AT_LAST) return void (timer = setTimeout(look, 50));
    // Only the query is different, such as the page of a list.
    if (!name && elsewhere) name = now.title || now.headings[0] || path;
    before = now;
    region.textContent = name;
  };
  timer = setTimeout(look, 50);
}
