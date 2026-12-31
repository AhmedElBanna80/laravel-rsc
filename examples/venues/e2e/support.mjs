// What the browser checks share.
import { existsSync, readdirSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { chromium, firefox, webkit } from 'playwright-core';

import { noticeFlicker } from './steady.mjs';

export const BASE_URL = process.env.BASE_URL ?? 'http://localhost:8000';
/** The app's entry script: a built file, or the source file on Vite's dev server. */
export const APP_SCRIPT = (url) => /\/build\/assets\/app-[^/]*\.js$|\/resources\/js\/app\.tsx$/.test(url.pathname);

/** The engine: `chromium`, `firefox`, or `webkit`, which is Safari's. */
export const BROWSER = process.env.BROWSER ?? 'chromium';

export function launch() {
  // Installed with `npx playwright-core install webkit firefox` in examples/venues.
  if (BROWSER !== 'chromium') return { firefox, webkit }[BROWSER].launch();
  const cache = join(homedir(), 'Library/Caches/ms-playwright');
  const build = existsSync(cache) ? readdirSync(cache).filter((d) => /^chromium-\d+$/.test(d)).sort().pop() : undefined;
  const executablePath =
    process.env.CHROME_PATH ??
    (build && join(cache, build, 'chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing'));
  // A document altered by a check has no address of its own, and Chrome then
  // keeps it away from Vite's dev server on this machine.
  const args = ['--disable-features=LocalNetworkAccessChecks'];
  return chromium.launch(executablePath ? { executablePath, args } : { channel: 'chrome', args });
}

let failed = 0;
let total = 0;
export function check(name, pass, detail = '') {
  total++;
  if (!pass) failed++;
  console.log(`${pass ? 'PASS' : 'FAIL'}  ${name}${detail ? `  (${detail})` : ''}`);
}
export const info = (name, detail) => console.log(`INFO  ${name}  (${detail})`);
export function finish() {
  console.log(`\n${total - failed} of ${total} checks passed`);
  process.exit(failed ? 1 : 0);
}

/** Runs in the page: React tells with some errors only that there was one (#520), and has the real one as its cause. */
const tellCause = () => addEventListener('error', ({ error }) => {
  if (error?.cause) console.error(`its cause, at ${location.pathname}${location.search}, ${Math.round(performance.now())} ms after the document: ${error.cause.stack ?? error.cause}`);
});

/** Errors and warnings the page reports, and what flickers in it, collected as they happen. */
export function watch(page, moment = 400) {
  const problems = [];
  page.addInitScript(noticeFlicker, moment).catch(() => {}); // Before the next page. The browser may be closed already.
  page.addInitScript(tellCause).catch(() => {});
  page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
  page.on('console', (message) => {
    if (message.type() !== 'error' && message.type() !== 'warning') return;
    // Firefox says this of the checks themselves, which look at a page that is still loading.
    if (message.text().includes('Layout was forced before the page was fully loaded')) return;
    // At once, to see between which checks it was.
    if (message.text().startsWith('flicker:')) info('noticed', message.text());
    const of = message.text().startsWith('Failed to load resource') ? ` ${message.location().url}` : '';
    const at = problems.push(`console ${message.type()}: ${message.text()}${of}`) - 1;
    // Playwright does not have the text of an error in Firefox.
    if (/^(Error|JSHandle@\w+)$/.test(message.text())) message.args()[0]?.evaluate((value) => String(value)).then((text) => (problems[at] += `: ${text}`), (reason) => (problems[at] += `: ${reason}`));
  });
  return problems;
}

/** The requests a page makes for content, in order. Not those of links in view, for a shell. */
export function contentRequests(page) {
  const requests = [];
  page.on('request', (request) => {
    const headers = request.headers();
    if (headers['x-rsc-shell']) return;
    if (headers['x-rsc-action']) requests.push('action');
    else if (headers['x-rsc-stream']) requests.push('stream');
    else if (headers['x-inertia'] === 'true') requests.push('inertia');
    else if (request.resourceType() === 'document') requests.push('document');
  });
  return requests;
}

/**
 * Changes the answers to visits: `alter` gets the lines (the page, then its slow parts)
 * and returns the new ones.
 */
export const alterVisits = (page, url, alter) =>
  page.route(url, async (route) => {
    if (route.request().headers()['x-inertia'] !== 'true') return route.continue();
    const response = await route.fetch();
    await route.fulfill({ response, body: alter((await response.text()).split('\n')).join('\n') });
  });

/** Visits as from an app with its own HTTP client: the slow parts need a second request. */
export const visitPlainly = (page, url, stream) =>
  page.route(url, (route) => {
    const { 'x-rsc-visit': _, ...headers } = route.request().headers();
    if (headers['x-rsc-stream'] && stream) return route.fulfill(stream);
    return route.continue({ headers });
  });

/** Runs in the page: has React taken over this element? Where a policy forbids text as a script: `waitForFunction(isHydrated, selector)`. */
export const isHydrated = (selector) => {
  const element = document.querySelector(selector);
  return !!element && Object.keys(element).some((key) => key.startsWith('__reactFiber'));
};
/** The same as text, for `waitForFunction` and `evaluate`. */
export const hydrated = (selector) => `(${isHydrated})(${JSON.stringify(selector)})`;

/** True when it happens within `timeout` ms. */
export const happens = (promise) => promise.then(() => true, () => false);

/**
 * Changes a file, and again when nothing came of it, as a person would: a Mac with many changes of files reports some very late
 * or not at all. `seen` gets the milliseconds that it may take: longer than a build, since another change starts that again. How often it saved, or 0 when it was never seen.
 */
export async function saveUntil(save, seen) {
  for (let times = 1; times <= 3; times++) {
    await save();
    if (await seen(60_000)) return times;
  }
  return 0;
}
/** Is it so within this time? Asks ten times a second, and an error means not yet. */
export async function until(right, timeout) {
  for (const end = Date.now() + timeout; Date.now() < end; await new Promise((resolve) => setTimeout(resolve, 100))) {
    if (await Promise.resolve().then(right).catch(() => false)) return true;
  }
  return false;
}
/** For the detail of a check. */
export const saved = (times) => (times > 1 ? `saved ${times} times` : '');
