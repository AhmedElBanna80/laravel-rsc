// PROTOTYPE. Browser checks for the two-request page at /slow:
// does the visitor see a loading client component at once, and does the slow
// part join the page afterwards without losing anything on the page?
//
// Start the servers with ./prototype.sh (which runs this), or run
// `npm run verify:slow` against servers that are already up.

import { existsSync, readdirSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { chromium } from 'playwright-core';

const BASE_URL = process.env.BASE_URL ?? 'http://localhost:8000';
const WAIT = 500; // extra delay for the second request, on top of the data's own delays
const PAGE = `${BASE_URL}/slow?wait=${WAIT}`;

const results = [];
const check = (name, pass, detail = '') => {
  results.push({ name, pass, detail });
  console.log(`${pass ? 'PASS' : 'FAIL'}  ${name}${detail ? `  (${detail})` : ''}`);
};
const info = (name, detail) => console.log(`INFO  ${name}  (${detail})`);

function browserPath() {
  if (process.env.CHROME_PATH) return process.env.CHROME_PATH;
  const cache = join(homedir(), 'Library/Caches/ms-playwright');
  const builds = existsSync(cache) ? readdirSync(cache).filter((d) => /^chromium-\d+$/.test(d)).sort() : [];
  for (const build of builds.reverse()) {
    const app = join(cache, build, 'chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing');
    if (existsSync(app)) return app;
  }
  return undefined;
}

const executablePath = browserPath();
const browser = await chromium.launch(executablePath ? { executablePath } : { channel: 'chrome' });
const hydrated = (selector) =>
  `(() => { const el = document.querySelector(${JSON.stringify(selector)}); return !!el && Object.keys(el).some((k) => k.startsWith('__reactFiber')); })()`;
const ms = (since) => `${Math.round(performance.now() - since)} ms`;

console.log('\nTwo-request loading (/slow)');
try {
  // 1. What the first response alone contains.
  {
    await fetch(PAGE); // warm up, so the timing below is not the first-ever render
    const started = performance.now();
    const html = await (await fetch(PAGE)).text();
    const took = performance.now() - started;
    info('first response time', `${Math.round(took)} ms; the slow parts take ${WAIT} ms plus about 1500 ms`);
    check('first response does not wait for the slow parts', took < WAIT, `${Math.round(took)} ms`);
    check('first HTML contains the fast server-rendered part', html.includes('Kasteel Ter Hooie</h2>'));
    check('first HTML contains the loading client component, rendered by Node', html.includes('class="loading"') && html.includes('Loading reviews'));
    check('first HTML contains the other client components\' real output', html.includes('Add Kasteel Ter Hooie to favorites'));
    // The known cost: no visitor without JavaScript ever sees this content.
    check('first HTML does not contain the slow parts (the known cost)', !html.includes('★') && !html.includes('Free this weekend'));
  }

  // 2. In a browser: loading components first, then the slow parts join.
  const context = await browser.newContext();
  const page = await context.newPage();
  const problems = [];
  page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
  page.on('console', (message) => {
    if (message.type() === 'error' || message.type() === 'warning') problems.push(`console ${message.type()}: ${message.text()}`);
  });
  const inertiaRequests = [];
  page.on('response', (response) => {
    if (response.status() >= 400) problems.push(`${response.status()} ${response.url()}`);
    const headers = response.request().headers();
    if (headers['x-inertia'] !== 'true') return;
    inertiaRequests.push({ only: headers['x-inertia-partial-data'] ?? '', type: response.headers()['content-type'] ?? '' });
  });

  {
    const started = performance.now();
    await page.goto(PAGE, { waitUntil: 'commit' });
    await page.locator('.loading').first().waitFor();
    info('loading component visible', ms(started));
    await page.evaluate(() => {
      window.__before = {
        h1: document.querySelector('h1'),
        card: document.querySelector('.card'),
        favorite: document.querySelector('button.favorite'),
        loading: document.querySelector('.loading'),
      };
    });

    await page.waitForFunction(hydrated('.loading'));
    await page.waitForFunction(() => document.querySelector('.loading .elapsed')?.textContent !== '0.0 s');
    check('loading component is hydrated in place and running (its clock moves)', await page.evaluate(() => window.__before.loading === document.querySelector('.loading')));
    check('seven loading components are showing (six cards and availability)', (await page.locator('.loading').count()) === 7, `${await page.locator('.loading').count()}`);

    // Use the page while the slow parts are still loading.
    await page.getByRole('button', { name: 'Add Kasteel Ter Hooie to favorites' }).click();
    await page.getByRole('button', { name: 'Remove Kasteel Ter Hooie from favorites' }).waitFor();
    await page.locator('.layout-counter').click();
    check('page is usable while the slow parts load', (await page.locator('.loading').count()) === 7 && (await page.locator('.rating').count()) === 0);

    await page.locator('.rating').first().waitFor();
    info('slow parts visible', ms(started));
    const after = await page.evaluate(() => ({
      h1: window.__before.h1 === document.querySelector('h1'),
      card: window.__before.card === document.querySelector('.card'),
      favorite: window.__before.favorite === document.querySelector('button.favorite'),
      loading: document.querySelectorAll('.loading').length,
      ratings: document.querySelectorAll('.rating').length,
      availability: !!document.querySelector('.availability h2'),
    }));
    check('slow parts replaced every loading component', after.loading === 0 && after.ratings === 6 && after.availability, JSON.stringify(after));
    check('the rest of the page was not rebuilt (same h1, card and favorite button nodes)', after.h1 && after.card && after.favorite);
    check('favorite chosen while loading is still on', await page.getByRole('button', { name: 'Remove Kasteel Ter Hooie from favorites' }).isVisible());
    check('Inertia page state chosen while loading is kept (layout counter)', (await page.locator('.layout-counter').textContent()) === 'Layout clicks: 1');
    const second = inertiaRequests[0];
    check(
      'exactly one extra request, an Inertia partial reload answered by Rust with JSON',
      inertiaRequests.length === 1 && second.only.includes('loaded') && /json/.test(second.type),
      JSON.stringify(inertiaRequests),
    );
  }

  // 3. Navigation: the new list appears with loading components, then fills in.
  {
    inertiaRequests.length = 0;
    await page.evaluate(() => (window.__search = document.querySelector('input[name=q]')));
    const started = performance.now();
    await page.getByRole('searchbox', { name: 'Search venues' }).fill('gent');
    await page.waitForFunction(() => document.querySelectorAll('.card').length === 1);
    info('navigation: new list visible', ms(started));
    const during = await page.evaluate(() => ({
      loading: document.querySelectorAll('.loading').length,
      ratings: document.querySelectorAll('.rating').length,
      name: document.querySelector('.card h2')?.textContent,
    }));
    check('navigation shows the new list at once, with loading components', during.name === 'Kasteel Ter Hooie' && during.loading === 2 && during.ratings === 0, JSON.stringify(during));

    await page.locator('.rating').first().waitFor();
    await page.locator('.availability h2').waitFor();
    info('navigation: slow parts visible', ms(started));
    check('navigation: slow parts replaced the loading components', (await page.locator('.loading').count()) === 0);
    const kept = await page.evaluate(() => ({
      search: window.__search === document.querySelector('input[name=q]'),
      focused: document.activeElement === document.querySelector('input[name=q]'),
      value: document.querySelector('input[name=q]').value,
    }));
    check('search box survives both steps (same node, focus, text)', kept.search && kept.focused && kept.value === 'gent', JSON.stringify(kept));
    check('favorite stays on through both steps', await page.getByRole('button', { name: 'Remove Kasteel Ter Hooie from favorites' }).isVisible());
    check('layout counter stays through both steps', (await page.locator('.layout-counter').textContent()) === 'Layout clicks: 1');
    check(
      'navigation is two requests: the visit, then the partial reload',
      inertiaRequests.length === 2 && inertiaRequests[0].only === '' && inertiaRequests[1].only.includes('loaded'),
      JSON.stringify(inertiaRequests),
    );
  }

  check('no errors or warnings in the browser', problems.length === 0, problems.slice(0, 3).join(' | ').slice(0, 400));
  await context.close();
} finally {
  await browser.close();
}

const failed = results.filter((r) => !r.pass);
console.log(`\n${results.length - failed.length} of ${results.length} checks passed`);
process.exit(failed.length ? 1 : 0);
