// Vite's dev server builds the Rust app again after a change to an .rsx file, and open
// pages show it without losing what was typed.
import { readFileSync, statSync, writeFileSync } from 'node:fs';

import { accessible, BASE_URL, check, finish, happens, hydrated, launch } from '../../venues/e2e/support.mjs';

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
  await hydrated(page, '.search input');
  await page.evaluate(() => (window.__same = true));
  await page.getByRole('searchbox').fill('heat');
  await page.waitForFunction(() => document.querySelectorAll('.card').length === 1);
  const title = (text) => happens(page.waitForFunction((text) => document.querySelector('h1')?.textContent === text, text, { timeout: 60_000 }));
  const overlay = page.locator('vite-error-overlay');

  // Only markup changes, so it is there while the program is still the one from before.
  const program = new URL('../../../target/debug/movies', import.meta.url);
  const shows = (selector, text) => happens(page.waitForFunction(([selector, text]) => document.querySelector(selector)?.textContent === text, [selector, text], { timeout: 60_000 }));
  let took = '';
  const isQuick = async (from, to, selector, text) => {
    const old = statSync(program).mtimeMs;
    const began = Date.now();
    save(from, to);
    const isThere = await shows(selector, text);
    took = `${Date.now() - began} ms`;
    return isThere && statSync(program).mtimeMs === old;
  };
  const isBuilt = async () => {
    const built = statSync(program).mtimeMs;
    for (const end = Date.now() + 60_000; Date.now() < end && statSync(program).mtimeMs === built; ) await page.waitForTimeout(100);
    await page.waitForTimeout(3000); // It starts, which takes longer on a busy computer.
    const answers = () => page.request.get(BASE_URL).then((answer) => answer.ok(), () => false);
    for (const end = Date.now() + 30_000; Date.now() < end && !(await answers()); ) await page.waitForTimeout(200);
    await page.waitForTimeout(300); // Vite reads that it runs.
    return statSync(program).mtimeMs !== built;
  };
  check('a changed text is there before the app is built again', await isQuick(HEADING, '<h1>Movies “now” 🎬</h1>', 'h1', 'Movies “now” 🎬'), took);
  check('also in what is cached', await isQuick('<h2>Most loved</h2>', '<h2>Loved by all</h2>', '.most-loved h2', 'Loved by all'), took);
  check('and an attribute of a plain tag', await isQuick('<aside className="most-loved">', '<aside className="best">', '.best h2', 'Most loved'), took);
  check('the build follows, and the page stays', (await isBuilt()) && (await shows('.best h2', 'Most loved')) && (await page.evaluate(() => window.__same === true)));
  check('a new tag is there before the build', await isQuick(HEADING, '<h1><b>Films</b></h1>', 'h1 > b', 'Films'), took);
  const summary = await page.locator('.card p:not(.muted)').first().textContent();
  check('also one around Rust code', await isQuick('<p>{&movie.summary}</p>', '<blockquote><p>It is: {&movie.summary}</p></blockquote>', '.card blockquote > p', `It is: ${summary}`), took);
  const LINK = '<p><Link href="/ask">Ask about the movies</Link></p>';
  check('and one that has moved', await isQuick(`${HEADING}\n        ${LINK}`, `${LINK}\n        ${HEADING}`, 'p + h1', 'Movies'), took);
  check('and the page is the same after the build', (await isBuilt()) && (await shows('p + h1', 'Movies')));

  const began = Date.now();
  save(HEADING, '<h1>{"FILMS".to_lowercase()}</h1>');
  check('a change of Rust code shows by itself', await title('films'), `${((Date.now() - began) / 1000).toFixed(1)} s`);
  const kept = async () => (await page.evaluate(() => window.__same === true)) && (await page.getByRole('searchbox').inputValue()) === 'heat';
  check('what was typed is still there, on the same document', await kept());

  // An error in a client component does not stop Rust, which then checks nothing that the component is given.
  const rating = new URL('../resources/js/components/RateButton.tsx', import.meta.url);
  const right = readFileSync(rating, 'utf8');
  const notice = page.locator('#inertia-rsc-notices');
  const second = await browser.newPage();
  try {
    writeFileSync(rating, `${right}\nvoid ('text' satisfies number);\n`);
    check('an error in a client component is on the page, with its line', await happens(notice.getByText(/RateButton\.tsx\D{1,3}\d+/).waitFor({ timeout: 20_000 })), (await notice.locator('pre').textContent().catch(() => '')).slice(0, 200));
    await accessible(page, 'with an error in a client component');
    await second.goto(BASE_URL);
    check('also on one that is opened later', await happens(second.locator('#inertia-rsc-notices').getByText('RateButton.tsx').waitFor({ timeout: 20_000 })));
    await notice.getByRole('button', { name: 'Hide' }).click();
    check('and can be hidden', (await notice.getByText('RateButton.tsx').count()) === 0);
  } finally {
    writeFileSync(rating, right);
  }
  check('it goes away when it is repaired', await happens(second.locator('#inertia-rsc-notices').waitFor({ state: 'detached', timeout: 20_000 })));
  await second.close();
  check('and the page is the same', await kept());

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
