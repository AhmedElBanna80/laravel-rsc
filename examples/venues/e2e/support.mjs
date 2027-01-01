// What the browser checks share.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { chromium, firefox, webkit } from 'playwright-core';

import { noticeFlicker } from './steady.mjs';

export const BASE_URL = process.env.BASE_URL ?? 'http://localhost:8000';
/** The app's entry script: a built file, or the source file on Vite's dev server. */
export const APP_SCRIPT = (url) => /\/build\/assets\/app-[^/]*\.js$|\/resources\/js\/app\.tsx$/.test(url.pathname);

/** The engine: `chromium`, `firefox`, or `webkit`, which is Safari's. */
export const BROWSER = process.env.BROWSER ?? 'chromium';

/** With `OLDEST=true`: an old browser, which `scripts/old-browsers.sh` has installed. */
export const isOldest = process.env.OLDEST === 'true';
const OLD_MAJOR = { chromium: '112', firefox: '113' };

/** Never another browser instead: some checks are left out in an old one. */
async function launchOldest() {
  const old = new URL(`../../../target/old-browsers/${BROWSER}/`, import.meta.url);
  const at = new URL('program.txt', old);
  if (!OLD_MAJOR[BROWSER] || !existsSync(at)) throw new Error(`no old ${BROWSER} here: run scripts/old-browsers.sh ${BROWSER}`);
  const executablePath = readFileSync(at, 'utf8').trim();
  // Playwright speaks to each Firefox in its own way, so an old one needs the old Playwright. Chromium understands the new one.
  const from = BROWSER === 'firefox' ? (await import(new URL('node_modules/playwright-core/index.js', old))).default : { chromium };
  const browser = await from[BROWSER].launch({ executablePath });
  const version = browser.version();
  if (version.split('.')[0] !== OLD_MAJOR[BROWSER]) throw new Error(`${BROWSER} ${version} is not the old one, ${OLD_MAJOR[BROWSER]}`);
  info('an old browser', `${BROWSER} ${version}`);
  return browser;
}

export async function launch() {
  if (isOldest) return launchOldest();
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
/** What axe finds on the page as it is now, each with its reason and the first place, and in how many places it cannot decide.
 * Its rules are those of WCAG and its own advice. */
export async function barriers(page) {
  // What is still moving has other colours.
  await page.evaluate(() => Promise.all(document.getAnimations().filter((one) => one.playState === 'running' && one.effect?.getComputedTiming().endTime !== Infinity).map((one) => one.finished.catch(() => {}))));
  if (!(await page.evaluate(() => 'axe' in window))) await page.evaluate(readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8'));
  return page.evaluate(async () => {
    const { violations, incomplete } = await window.axe.run(document, { resultTypes: ['violations', 'incomplete'] });
    return {
      found: violations.map(({ id, help, nodes }) => `${id}: ${help}, at ${nodes[0].target} (${nodes.length})`),
      undecided: incomplete.reduce((sum, { nodes }) => sum + nodes.length, 0),
    };
  });
}
/** Can everyone use the page as it is now, in light and dark? Call it also after something has opened. */
export async function accessible(page, what) {
  for (const colorScheme of ['dark', 'light']) {
    await page.emulateMedia({ colorScheme });
    const { found, undecided } = await barriers(page);
    check(`accessible: ${what}, ${colorScheme}`, found.length === 0, found.join(' | ').slice(0, 800) || (undecided ? `${undecided} undecided` : ''));
  }
  await page.emulateMedia({ colorScheme: null });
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

/** Runs in the page. */
const inWords = (value) => {
  if (typeof value !== 'object' || value === null || value instanceof Error) return String(value);
  try {
    return JSON.stringify(value);
  } catch {
    return String(value); // It contains itself.
  }
};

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
    // Chrome 112 says this when a page asks what it can measure.
    if (isOldest && message.text() === 'Deprecated API for given entry type.') return;
    // At once, to see between which checks it was.
    if (message.text().startsWith('flicker:')) info('noticed', message.text());
    const of = message.text().startsWith('Failed to load resource') ? ` ${message.location().url}` : '';
    const at = problems.push(`console ${message.type()}: ${message.text()}${of}`) - 1;
    // Playwright does not have the text of an error or an object in Firefox.
    if (/^Error$|JSHandle@\w+/.test(message.text())) Promise.all(message.args().map((value) => value.evaluate(inWords))).then((words) => (problems[at] += `: ${words.join(' ')}`), (reason) => (problems[at] += `: ${reason}`));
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

/** Runs in the page: remembers that something was visible, also when that was short and the computer was busy. */
const remember = ({ selector, ending, number }) => {
  const seen = (window.__seen ??= new Set());
  const matching = () => [...document.querySelectorAll(selector)].filter((element) => element.checkVisibility() && element.textContent.endsWith(ending));
  let before = matching(); // Of the page that is left, for example.
  new MutationObserver(() => {
    const now = matching();
    before = before.filter((element) => now.includes(element));
    if (now.length > before.length) seen.add(number);
  }).observe(document, { subtree: true, childList: true, attributes: true, characterData: true });
};
let calls = 0;
const wasThere = (page, number) => () => happens(page.waitForFunction((number) => window.__seen?.has(number), number));
/**
 * For something that comes for a short time. Call it before the click that brings it, and what it returns after that:
 * did it come? `ending` is the end of its text.
 */
export async function sees(page, selector, ending = '') {
  const number = ++calls;
  await page.evaluate(remember, { selector, ending, number });
  return wasThere(page, number);
}
/** For something that must not come: what it returns tells at once whether it has come so far. */
export async function watchesFor(page, selector) {
  const number = ++calls;
  await page.evaluate(remember, { selector, ending: '', number });
  return () => page.evaluate((number) => window.__seen.has(number), number);
}
/** `sees` for something in the next document. Call it before `goto`. */
export async function seesInNext(page, selector, ending = '') {
  const number = ++calls;
  await page.addInitScript(remember, { selector, ending, number });
  return wasThere(page, number);
}
