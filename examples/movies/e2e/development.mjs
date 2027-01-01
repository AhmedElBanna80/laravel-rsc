// Vite's dev server builds the Rust app again after a change to an .rsx file, and open
// pages show it without losing what was typed.
import { readFileSync, statSync, writeFileSync } from 'node:fs';

import { BASE_URL, check, finish, happens, hydrated, launch } from '../../venues/e2e/support.mjs';

const file = new URL('../resources/rsx/pages.rsx', import.meta.url);
const original = readFileSync(file, 'utf8');
const save = (from, to) => {
  if (!original.includes(from)) throw new Error(`pages.rsx has no ${from}`);
  writeFileSync(file, original.replace(from, to));
};
const HEADING = '<h1>Movies</h1>';
const browser = await launch();
try {
  const page = await browser.newPage();
  await page.goto(BASE_URL);
  await page.waitForFunction(hydrated('.search input'));
  await page.evaluate(() => (window.__same = true));
  await page.getByRole('searchbox').fill('heat');
  await page.waitForFunction(() => document.querySelectorAll('.card').length === 1);
  const title = (text) => happens(page.waitForFunction((text) => document.querySelector('h1')?.textContent === text, text, { timeout: 60_000 }));
  const overlay = page.locator('vite-error-overlay');

  // Only texts change, so they are there while the program is still the one from before.
  const program = new URL('../../../target/debug/movies', import.meta.url);
  const shows = (selector, text) => happens(page.waitForFunction(([selector, text]) => document.querySelector(selector)?.textContent === text, [selector, text], { timeout: 60_000 }));
  const isQuick = async (from, to, selector, text) => {
    const old = statSync(program).mtimeMs;
    save(from, to);
    return (await shows(selector, text)) && statSync(program).mtimeMs === old;
  };
  check('a changed text is there before the app is built again', await isQuick(HEADING, '<h1>Movies “now” 🎬</h1>', 'h1', 'Movies “now” 🎬'));
  check('also in what is cached', await isQuick('<h2>Most loved</h2>', '<h2>Loved by all</h2>', '.most-loved h2', 'Loved by all'));
  check('and an attribute of a plain tag', await isQuick('<aside className="most-loved">', '<aside className="best">', '.best h2', 'Most loved'));
  const built = statSync(program).mtimeMs;
  for (const end = Date.now() + 60_000; Date.now() < end && statSync(program).mtimeMs === built; ) await page.waitForTimeout(100);
  await page.waitForTimeout(3000); // It starts.
  check('the build follows, and the page stays', (await shows('.best h2', 'Most loved')) && (await page.evaluate(() => window.__same === true)) && statSync(program).mtimeMs !== built);

  const began = Date.now();
  save(HEADING, '<h1><b>Films</b></h1>');
  check('a change to markup shows by itself', await title('Films'), `${((Date.now() - began) / 1000).toFixed(1)} s`);
  const kept = async () => (await page.evaluate(() => window.__same === true)) && (await page.getByRole('searchbox').inputValue()) === 'heat';
  check('what was typed is still there, on the same document', await kept());

  save(HEADING, '<h1>{films}</h1>');
  const reported = await happens(overlay.waitFor({ timeout: 60_000 }));
  const message = reported ? await overlay.evaluate((element) => element.shadowRoot.querySelector('.message-body').textContent) : '';
  check('an error from the compiler is on the page', message.includes('films') && message.includes('resources/rsx/pages.rsx:'), message.slice(0, 200).replaceAll('\n', ' '));
  save('<h1>Movies</h1>', '<h1><b>Cinema</b></h1>');
  check('and goes away when it is repaired', (await title('Cinema')) && (await happens(overlay.waitFor({ state: 'detached', timeout: 5000 }))));
  check('with everything else as it was', await kept());
} finally {
  writeFileSync(file, original);
  await browser.close();
}
finish();
