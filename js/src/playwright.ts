// For browser tests with Playwright, like `@next/playwright`.

type Route = { request: () => { method: () => string; headers: () => Record<string, string> }; fallback: () => Promise<void> };
type Handler = (route: Route) => Promise<void>;
/** Playwright's `page`, as far as it is needed here. */
type Page = { route: (url: string, handler: any) => Promise<unknown>; unroute: (url: string, handler: any) => Promise<unknown> };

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
export async function instant<T>(page: Page, callback: () => Promise<T>): Promise<T> {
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
