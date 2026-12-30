// A page inside another page: `<Link into="modal">` shows the content of the page that it
// leads to in `<Slot name="modal">`. Next.js does this with parallel and intercepting routes.
//
// The content is a prop of the page behind it, named `content@modal`, so that the browser's
// history has it too: going back closes it, and going forward opens it.

import { http, router, usePage } from '@inertiajs/react';
import { useEffect, type ReactNode } from 'react';

import { decode, isServerContent, type ServerContent } from './decoder.js';
import { extendClient, unanswered } from './http.js';
import { Safely } from './rsc.js';
import { liveIn, open, slotOf, withoutSlots, type Opened, type PageData } from './slot-state.js';

export type SlotProps = {
  name: string;
  /** While nothing is open in it. */
  children?: ReactNode;
};

/** The place on a page for what `<Link into="…">` opens. */
export default function Slot({ name, children }: SlotProps): ReactNode {
  const page = usePage() as unknown as PageData;
  useEffect(() => open.mount(name), [name]);
  // Also when the browser's history brought it.
  useEffect(() => open.show(page), [page]);
  useEffect(() => router.on('before', closing), []);
  const prop = Object.keys(page.props).find((key) => slotOf(key) === name);
  return prop === undefined ? children : <Safely content={page.props[prop] as ServerContent} stays />;
}

/** When the page comes back without what was open, the browser's history has no place left for that. */
function closing({ detail: { visit } }: { detail: { visit: { async: boolean; url: URL; replace: boolean } } }): void {
  if (visit.async && open.current?.url === visit.url.pathname + visit.url.search) visit.replace = true;
}

let last = 0;
const nothing = () => {};

export async function openIn(name: string, href: string, version: string | null, { replace, ...options }: { replace: boolean } & object): Promise<void> {
  // Without a place for it, and for whatever is not a page with content, it is a visit.
  const visit = () => router.visit(href, { replace, ...options });
  if (!open.has(name)) return visit();
  const turn = ++last;
  const from = location.href;
  const url = new URL(href, from);
  let page: PageData | undefined;
  try {
    extendClient();
    const client = http.getClient() as unknown as { request: (config: object) => Promise<{ data: string; headers: Record<string, string> }> };
    const { data, headers } = await client.request({
      method: 'get',
      url: url.href,
      headers: { Accept: 'text/html, application/xhtml+xml', 'X-Inertia': true, 'X-Rsc-Slot': name, ...(version !== null && { 'X-Inertia-Version': version }) },
    });
    if (headers['x-inertia']) page = JSON.parse(data) as PageData;
  } catch {
    // The visit shows what is wrong.
  }
  // The visitor has clicked something else.
  if (turn !== last || location.href !== from) return;
  const prop = page && Object.keys(page.props).find((key) => isServerContent(page.props[key]));
  // Another address: a redirect, for example to the login page.
  if (!page || prop === undefined || new URL(page.url, from).pathname !== url.pathname) return visit();
  const { url: answered, props } = page;
  const live = liveIn(name, prop, page);
  // Shown at once with its new address. Otherwise React would wait, and then keep it back for 300 ms.
  await decode(props[prop] as ServerContent).then(nothing, nothing);
  if (turn !== last || location.href !== from) return;
  const askAgain = unanswered();
  await new Promise<void>((resolve) => {
    (replace ? router.replace : router.push).call(router, {
      url: answered + url.hash,
      props: (now: Record<string, unknown>) => {
        const opened: Opened = { name, behind: open.current?.behind ?? hereWithoutHash() };
        return { ...withoutSlots(now), [`${prop}@${name}`]: props[prop], $slot: opened } as never;
      },
      // Inertia listens for these, and asks for them by this name: see `both` in http.ts.
      liveProps: { ...withoutSlots(open.page?.liveProps), ...live },
      preserveState: true,
      preserveScroll: true,
      onFinish: () => resolve(),
      ...options,
    });
  });
  askAgain();
}

const hereWithoutHash = () => location.pathname + location.search;
