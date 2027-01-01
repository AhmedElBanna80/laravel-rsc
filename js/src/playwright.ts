// For browser tests with Playwright, like `@next/playwright`.

type Route = { request: () => { method: () => string; headers: () => Record<string, string> }; fallback: () => Promise<void> };
type Handler = (route: Route) => Promise<void>;
/** Playwright's `page`, as far as it is needed here. */
type Page = {
  route: (url: string, handler: any) => Promise<unknown>;
  unroute: (url: string, handler: any) => Promise<unknown>;
  waitForFunction: (run: any, argument?: any, options?: { timeout?: number }) => Promise<unknown>;
  evaluate: (run: any, argument?: any) => Promise<any>;
};
/** In milliseconds. Without it, Playwright's own time limit. */
type Waiting = { timeout?: number };

/**
 * While `callback` runs, only what a visit can show at once comes on screen: what was fetched in
 * advance, for example by `<Link prefetch="shell">`. The answers to the visits themselves, and
 * the slow parts, wait until it is done.
 *
 *     await instant(page, async () => {
 *       await page.getByRole('link', { name: 'Dunes' }).click();
 *       await expect(page.getByRole('heading', { name: 'Dunes' })).toBeVisible();
 *     });
 *     await expect(page.getByText('f/8')).toBeVisible();
 *
 * It is for visits. A document that `page.goto` loads arrives as usual.
 */
export async function instant<T>(page: Pick<Page, 'route' | 'unroute'>, callback: () => Promise<T>): Promise<T> {
  let release: () => void = () => {};
  const released = new Promise<void>((resolve) => (release = resolve));
  const handler: Handler = async (route) => {
    const request = route.request();
    const headers = request.headers();
    const visit = request.method() === 'GET' && (headers['x-inertia'] !== undefined || headers['x-rsc-stream'] !== undefined);
    if (visit && headers.purpose !== 'prefetch') await released;
    // The visitor may have left the page in the meantime.
    await route.fallback().catch(() => {});
  };
  await page.route('**/*', handler);
  try {
    return await callback();
  } finally {
    release();
    await page.unroute('**/*', handler);
  }
}

/** What is used of React's own notes about a part of the page. */
type Fiber = { tag: number; memoizedState: any; child: Fiber | null; sibling: Fiber | null; stateNode: any };

/** Runs in the page, so it can use nothing from outside. */
const belongsToReact = (selector: string): boolean => {
  const element = document.querySelector(selector);
  return element !== null && Object.keys(element).some((key) => key.startsWith('__reactFiber$'));
};

/**
 * Runs in the page, so it can use nothing from outside. Has React taken over the app, and, with `all`, is no
 * `<Suspense>` still waiting? Parts that are hidden, such as pages that `keepPages` keeps, do not count.
 */
const isTakenOver = (all: boolean): boolean => {
  const SUSPENSE = 13;
  const OFFSCREEN = 22;
  const ACTIVITY = 31;
  const roots: Fiber[] = [];
  // Inertia finds its element by an id.
  for (const element of document.querySelectorAll('[id]')) {
    const key = Object.keys(element).find((key) => key.startsWith('__reactContainer$'));
    const root = key && (element as any)[key]?.stateNode?.current;
    if (root) roots.push(root);
  }
  const isReady = (root: Fiber): boolean => {
    if (root.memoizedState?.isDehydrated) return false;
    const open = root.child ? [root.child] : [];
    for (let fiber = open.pop(); fiber; fiber = open.pop()) {
      if (fiber.sibling) open.push(fiber.sibling);
      if (fiber.tag === OFFSCREEN && fiber.memoizedState !== null) continue;
      // `keepPages` has one around each page. React takes over what is in it after the rest.
      if (fiber.tag === ACTIVITY && fiber.memoizedState !== null) return false;
      if (fiber.tag === SUSPENSE && fiber.memoizedState !== null) {
        // HTML that is complete, and that React has yet to take over, starts with `$`. `$?` and `$~` still wait for the server,
        // and with `$!` the browser draws the part itself.
        const html = fiber.memoizedState.dehydrated;
        if (all || html?.data === '$') return false;
      }
      if (fiber.child) open.push(fiber.child);
    }
    return true;
  };
  // One that has drawn nothing yet may be the app's, or one that has nothing to draw beside it.
  return roots.some((root) => root.child) && roots.every(isReady);
};

async function until(page: Pick<Page, 'waitForFunction'>, run: unknown, argument: unknown, options: Waiting, missing: string): Promise<void> {
  try {
    await page.waitForFunction(run, argument, options);
  } catch (error) {
    if (error instanceof Error && error.name === 'TimeoutError') error.message = `${missing}\n${error.message}`;
    throw error;
  }
}

/**
 * Waits until React has taken over the page, so that a click or a typed letter reaches its components. Slow parts may
 * still be on their way. With a selector it waits only for the first element that matches it.
 *
 *     await page.goto('/venue');
 *     await hydrated(page);
 */
export function hydrated(page: Pick<Page, 'waitForFunction'>, options?: Waiting): Promise<void>;
export function hydrated(page: Pick<Page, 'waitForFunction'>, selector: string, options?: Waiting): Promise<void>;
export function hydrated(page: Pick<Page, 'waitForFunction'>, first?: string | Waiting, second?: Waiting): Promise<void> {
  const [selector, options = {}] = typeof first === 'string' ? [first, second] : [undefined, first];
  return selector === undefined
    ? until(page, isTakenOver, false, options, 'React has not taken over the page.')
    : until(page, belongsToReact, selector, options, `React has not taken over \`${selector}\`, or it is not there.`);
}

/**
 * Waits until no `<Suspense>` on the page shows its fallback, and React has taken over all of it. After a click, first
 * wait for something of the new page: until that comes, the old one is there, and complete.
 */
export function streamed(page: Pick<Page, 'waitForFunction'>, options: Waiting = {}): Promise<void> {
  return until(page, isTakenOver, true, options, 'A slow part of the page has not come, or React has not taken over the page.');
}

/** What `barriers` found. Each text has the rule, what it asks, the first place, and the number of places. */
export type Barriers = {
  /** What keeps people from using the page. */
  found: string[];
  /** What axe cannot decide, for example the contrast of a text over a picture. Look at it yourself. */
  undecided: string[];
};

/**
 * Looks with axe for what keeps people from using the page as it is now. Call it again after something has opened.
 * `axe` is the package `axe-core` of your app. It does not look into frames.
 *
 *     import axe from 'axe-core';
 *
 *     expect((await barriers(page, axe)).found).toEqual([]);
 */
export async function barriers(page: Pick<Page, 'evaluate'>, axe: { source: string }): Promise<Barriers> {
  // What is still moving has other colours. One that follows the scrolling never ends.
  await page.evaluate(async () => {
    const moving = document.getAnimations().filter((one) => one.playState === 'running' && one.timeline === document.timeline && one.effect?.getComputedTiming().endTime !== Infinity);
    await Promise.all(moving.map((one) => one.finished.catch(() => {})));
  });
  if (!(await page.evaluate(() => 'axe' in window))) await page.evaluate(axe.source);
  return page.evaluate(async () => {
    const { violations, incomplete } = await (window as any).axe.run(document, { resultTypes: ['violations', 'incomplete'], iframes: false });
    const inWords = ({ id, help, nodes }: { id: string; help: string; nodes: { target: unknown[] }[] }) => `${id}: ${help}, at ${nodes[0]?.target} (${nodes.length})`;
    return { found: violations.map(inWords), undecided: incomplete.map(inWords) };
  });
}
