// Does an Inertia page with server content hydrate the way a Next.js page does,
// and is navigation answered by Rust alone? Run with ../run.sh.

import { APP_SCRIPT, BASE_URL, check, finish, happens, hydrated, info, isHydrated, launch, streamed, watch } from './support.mjs';

const SSR_URL = process.env.SSR_URL ?? 'http://127.0.0.1:13714';
const NODE_CAN_STOP = !process.env.SKIP_NODE_DOWN;
const browser = await launch();

try {
  // 1. First visit, no JavaScript: what does the HTML alone contain?
  {
    const started = performance.now();
    const html = await (await fetch(`${BASE_URL}/?q=gent`)).text();
    info('first visit response time', `${Math.round(performance.now() - started)} ms`);
    check('HTML contains the server component (rendered by Rust)', html.includes('Kasteel Ter Hooie</h2>'));
    check('HTML contains the client components\' real output', html.includes('Add Kasteel Ter Hooie to favorites') && /<input[^>]*name="q"[^>]*value="gent"/.test(html));
    check('HTML contains the fallbacks of slow parts', html.includes('Checking availability this weekend…</p>'));

    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    await page.goto(`${BASE_URL}/?q=gent`);
    check('page is readable with JavaScript off', (await page.locator('.card h2').allTextContents()).join() === 'Kasteel Ter Hooie');
    await context.close();
  }

  // 2. Hydration: are the server's DOM nodes adopted, and does typed text survive?
  const context = await browser.newContext();
  const page = await context.newPage();
  const problems = watch(page);
  const inertiaVisits = [];
  page.on('response', async (response) => {
    if (response.request().headers()['x-inertia'] !== 'true') return;
    // Playwright does not have the text of an answer that comes bit by bit. Once more, then.
    const body = await (await page.request.get(response.url(), { headers: await response.request().allHeaders() })).text().catch(() => '');
    inertiaVisits.push({ url: response.url(), type: response.headers()['content-type'], hasFlight: body.includes('"flight"') });
  });
  {
    // Hold back the app's JavaScript so there is time to use the page before hydration.
    let start;
    const started = new Promise((resolve) => (start = resolve));
    await page.route(APP_SCRIPT, async (route) => {
      await started;
      await route.continue();
    });
    await page.goto(BASE_URL, { waitUntil: 'commit' });
    await page.locator('.availability > p').waitFor();
    await page.evaluate(() => {
      window.__before = {
        h1: document.querySelector('h1'),
        card: document.querySelector('.card'),
        favorite: document.querySelector('button.favorite'),
        search: document.querySelector('input[name=q]'),
        counter: document.querySelector('.layout-counter'),
      };
    });
    check('before hydration: favorite button is real HTML, not a placeholder', (await page.locator('button.favorite').first().getAttribute('aria-label')) === 'Add Kasteel Ter Hooie to favorites');
    await page.locator('input[name=q]').pressSequentially('ge');
    check('before hydration: React has not started', !(await page.evaluate(isHydrated, 'h1')));

    const tooEarly = (waiting) => waiting.then(() => 'it did not wait', (error) => error.message.split('\n')[0]);
    const [whole, one, all] = await Promise.all([hydrated(page, undefined, { timeout: 300 }), hydrated(page, 'h1', { timeout: 300 }), streamed(page, { timeout: 300 })].map(tooEarly));
    check('the helpers for tests wait for React, and say so', whole.startsWith('React has not') && one.includes('`h1`') && all.startsWith('A slow part'), [whole, one, all].join(' | '));
    start();
    await hydrated(page);
    check('`hydrated` without a selector: all that is there belongs to React', (await page.evaluate(isHydrated, 'input[name=q]')) && (await page.evaluate(isHydrated, 'button.favorite')));
    const after = await page.evaluate(() => {
      const now = (s) => document.querySelector(s);
      const b = window.__before;
      return {
        h1: b.h1 === now('h1'),
        card: b.card === now('.card'),
        favorite: b.favorite === now('button.favorite'),
        search: b.search === now('input[name=q]'),
        counter: b.counter === now('.layout-counter'),
        typed: now('input[name=q]').value,
        focused: document.activeElement === now('input[name=q]'),
      };
    });
    check('hydration keeps server component nodes (h1, card)', after.h1 && after.card);
    check('hydration keeps client component nodes (favorite button, search input)', after.favorite && after.search);
    check('hydration keeps the Inertia page\'s own nodes', after.counter);
    check('text typed before hydration is still in the input, with focus', after.typed === 'ge' && after.focused, `value "${after.typed}", focused ${after.focused}`);
    await page.unroute(APP_SCRIPT);
  }

  // 3. Interaction after hydration.
  {
    await page.locator('input[name=q]').fill('');
    await page.waitForURL((url) => url.search === '');
    await page.locator('.card h2', { hasText: 'Kasteel Ter Hooie' }).waitFor();
    await page.getByRole('button', { name: 'Add Kasteel Ter Hooie to favorites' }).click();
    await page.getByRole('button', { name: 'Remove Kasteel Ter Hooie from favorites' }).waitFor();
    check('client component works (favorite toggle, lazily loaded code)', true);
    await page.locator('.layout-counter').click();
    check('Inertia page state works (layout counter)', (await page.locator('.layout-counter').textContent()) === 'Layout clicks: 1');
  }

  // 4. Navigation with the Node process stopped: Rust alone must answer.
  {
    if (NODE_CAN_STOP) {
      await fetch(`${SSR_URL}/shutdown`).catch(() => {});
      await new Promise((resolve) => setTimeout(resolve, 300));
      const nodeDown = await fetch(`${SSR_URL}/health`).then(() => false, () => true);
      check('Node SSR process is stopped for the navigation test', nodeDown);
    }

    inertiaVisits.length = 0;
    await page.evaluate(() => (window.__search = document.querySelector('input[name=q]')));
    const started = performance.now();
    await page.getByRole('searchbox', { name: 'Search venues' }).fill('gent');
    await page.waitForURL(/\?q=gent$/);
    await page.locator('.card h2').filter({ hasNotText: 'Kasteel Ter Hooie' }).first().waitFor({ state: 'detached' });
    info('navigation time, keystroke to new list', `${Math.round(performance.now() - started)} ms`);

    // The text is there when the last slow part is there.
    for (let i = 0; i < 100 && !inertiaVisits.some((v) => /\?q=/.test(v.url)); i++) await page.waitForTimeout(50);
    const visit = inertiaVisits[0];
    check('navigation is an Inertia visit answered with JSON holding Rust\'s output', !!visit && /json/.test(visit.type ?? '') && visit.hasFlight, visit ? `${visit.type}` : 'no visit seen');
    check('server-rendered list updated', (await page.locator('.card h2').allTextContents()).join() === 'Kasteel Ter Hooie');
    // Inertia writes the title shortly after the page itself.
    const titled = await page.waitForFunction(() => document.title.includes('gent'), null, { timeout: 2000 }).then(() => true, () => false);
    check('page title updated', titled, await page.title());
    const kept = await page.evaluate(() => ({
      search: window.__search === document.querySelector('input[name=q]'),
      focused: document.activeElement === document.querySelector('input[name=q]'),
      value: document.querySelector('input[name=q]').value,
    }));
    check('search box survives navigation (same node, focus, text)', kept.search && kept.focused && kept.value === 'gent');
    check('client state inside the server component survives (favorite stays on)', await page.getByRole('button', { name: 'Remove Kasteel Ter Hooie from favorites' }).isVisible());
    check('Inertia page state survives (layout counter)', (await page.locator('.layout-counter').textContent()) === 'Layout clicks: 1');
  }

  check('no errors or warnings in the browser', problems.length === 0, problems.slice(0, 3).join(' | ').slice(0, 400));
  await context.close();

  // 5. First visit while Node is down: Inertia falls back to rendering in the browser.
  if (NODE_CAN_STOP) {
    const fallback = await browser.newContext();
    const fallbackPage = await fallback.newPage();
    const fallbackProblems = watch(fallbackPage);
    await fallbackPage.goto(BASE_URL);
    const isThere = await happens(fallbackPage.getByRole('button', { name: 'Add Kasteel Ter Hooie to favorites' }).waitFor());
    check('with Node down, a first visit still works (rendered in the browser)', isThere && fallbackProblems.length === 0, fallbackProblems.slice(0, 2).join(' | ').slice(0, 300));
    await fallback.close();
  }
} finally {
  await browser.close();
}

finish();
