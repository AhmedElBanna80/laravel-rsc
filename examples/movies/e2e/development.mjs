// Vite's dev server builds the Rust app again after a change to an .rsx file, and open
// pages show it without losing what was typed.
import { readFileSync, writeFileSync } from 'node:fs';

import { BASE_URL, check, finish, happens, hydrated, launch, saved, saveUntil } from '../../venues/e2e/support.mjs';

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
  const title = (text) => (timeout) => happens(page.waitForFunction((text) => document.querySelector('h1')?.textContent === text, text, { timeout }));
  const overlay = page.locator('vite-error-overlay');

  const began = Date.now();
  const films = await saveUntil(() => save(HEADING, '<h1>Films</h1>'), title('Films'));
  check('a change to markup shows by itself', films > 0, `${((Date.now() - began) / 1000).toFixed(1)} s ${saved(films)}`);
  const kept = async () => (await page.evaluate(() => window.__same === true)) && (await page.getByRole('searchbox').inputValue()) === 'heat';
  check('what was typed is still there, on the same document', await kept());

  const reported = await saveUntil(() => save(HEADING, '<h1>{films}</h1>'), (timeout) => happens(overlay.waitFor({ timeout })));
  const message = reported ? await overlay.evaluate((element) => element.shadowRoot.querySelector('.message-body').textContent) : '';
  check('an error from the compiler is on the page', message.includes('films') && message.includes('resources/rsx/pages.rsx:'), `${message.slice(0, 200).replaceAll('\n', ' ')} ${saved(reported)}`);
  const cinema = await saveUntil(() => save(HEADING, '<h1>Cinema</h1>'), title('Cinema'));
  check('and goes away when it is repaired', cinema > 0 && (await happens(overlay.waitFor({ state: 'detached', timeout: 5000 }))), saved(cinema));
  check('with everything else as it was', await kept());
} finally {
  writeFileSync(file, original);
  await browser.close();
}
finish();
