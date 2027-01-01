// Pages that stay as they were when the visitor leaves them (`keepPages`), and what an
// action changes on them.
import { BASE_URL, check, finish, happens, hydrated, isHydrated, launch, streamed, watch } from '../../venues/e2e/support.mjs';

const browser = await launch();
try {
  const page = await browser.newPage();
  const problems = watch(page);
  const heading = (name) => happens(page.getByRole('heading', { name, level: 1 }).waitFor({ timeout: 5000 }));
  const main = page.locator('main:visible');

  await page.addInitScript(() => {
    window.__titles = new Set();
    new MutationObserver(() => window.__titles.add(document.title)).observe(document, { childList: true, subtree: true });
  });
  await page.goto(BASE_URL);
  await hydrated(page);
  await page.waitForTimeout(100);
  const titles = await page.evaluate(() => [...window.__titles].filter((title, at) => at > 0 || title !== ''));
  check('the title is never away while React starts', titles.join() === 'Movies', JSON.stringify(titles));
  check('the title comes from Rust', (await page.title()) === 'Movies', await page.title());
  const search = page.getByRole('searchbox');
  await search.fill('heat');
  await happens(page.waitForFunction(() => document.querySelectorAll('.card').length === 1));
  await page.evaluate(() => (document.querySelector('.search').__mine = true));

  await main.getByRole('link', { name: 'Heat' }).first().click();
  check('another page', (await heading('Heat')) && (await page.title()) === 'Heat (1995)', await page.title());
  check('its description', ((await page.locator('meta[name=description]').getAttribute('content')) ?? '').length > 10);
  await main.getByLabel('Your name').fill('Jo');
  await main.getByLabel('Review', { exact: true }).fill('Half a rev');

  await page.goBack();
  await heading('Movies');
  const same = () => page.evaluate(() => [...document.querySelectorAll('.search')].some((form) => form.__mine && form.checkVisibility()));
  check('back: what was typed is there, in the same elements', (await search.inputValue()) === 'heat' && (await same()));
  check('and the title of that page', (await page.title()) === 'Movies' && (await page.locator('meta[name=description]').count()) === 0, await page.title());
  await page.goForward();
  await heading('Heat');
  await streamed(page); // Of the page on screen, not of the hidden one.
  check('forward: the half-written review is there', (await main.getByLabel('Review', { exact: true }).inputValue()) === 'Half a rev');

  const loves = async () => Number((await main.getByRole('button', { name: /very much/ }).textContent()).replace(/\D/g, ''));
  const before = await loves();
  await main.getByRole('button', { name: /very much/ }).click();
  await page.locator('.rate[aria-pressed=true]:visible').waitFor();
  await page.goBack();
  await heading('Movies');
  check('back after an action: the page has the change', await happens(page.locator('.card:visible', { hasText: `❤️ ${before + 1}` }).waitFor({ timeout: 5000 })), await page.locator('.card:visible').first().textContent());
  check('and what was typed', (await search.inputValue()) === 'heat');

  // More pages than are kept.
  await page.goForward();
  await heading('Heat');
  for (const [, name] of [[1], [2], [3], [4]].entries()) {
    await main.getByRole('link', { name: '← All movies' }).click();
    await heading('Movies');
    await main.locator('.card h2 a').nth(name[0] + 1).click();
    await page.waitForFunction(() => /^\/movies/.test(location.pathname) && [...document.querySelectorAll('.review-form')].some((form) => form.checkVisibility()));
  }
  const kept = await page.locator('main').count();
  check('not more pages than asked for are kept', kept === 4, `${kept} with the one on screen`);
  // React takes over what is in such a page after the rest. With a pause between its pieces of work, that can be seen.
  const paused = await browser.newPage();
  await paused.addInitScript(() => {
    const { postMessage } = MessagePort.prototype;
    MessagePort.prototype.postMessage = function (...all) {
      setTimeout(() => postMessage.apply(this, all), 400);
    };
  });
  await paused.goto(BASE_URL);
  await hydrated(paused);
  check('`hydrated` also waits for what is in a page that can be kept', await paused.evaluate(isHydrated, '.search input'));
  await paused.close();

  // A form that Inertia sends may sign someone out.
  await page.evaluate(() => document.dispatchEvent(new CustomEvent('inertia:finish', { detail: { visit: { method: 'post' } } })));
  check('after such a form no hidden page is left', await happens(page.waitForFunction(() => document.querySelectorAll('main').length === 1, null, { timeout: 2000 })));
  // Development mode advises this for a small query that a busy computer took a moment longer for.
  const wrong = problems.filter((problem) => !/could show nothing for 1?\d\d ms, until this was ready: `pages::Rate`\./.test(problem));
  check('no errors or warnings', wrong.length === 0, wrong.join(' | ').slice(0, 500));
} finally {
  await browser.close();
}
finish();
