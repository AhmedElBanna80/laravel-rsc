// Slow parts as HTML, and navigation in one request, as in Next.js.
// Run with ../run.sh.
import { APP_SCRIPT, BASE_URL, BROWSER, check, contentRequests, finish, happens, hydrated, isHydrated, launch, watch } from './support.mjs';

const browser = await launch();
const RATING = /<p class="rating">★ \d/;

/** A page whose own scripts are held back until `release`. */
async function held(path) {
  const page = await browser.newPage();
  const problems = watch(page);
  let release;
  const gate = new Promise((resolve) => (release = resolve));
  await page.route(APP_SCRIPT, async (route) => {
    await gate;
    await route.continue().catch(() => {});
  });
  await page.goto(BASE_URL + path, { waitUntil: 'commit' });
  return { page, problems, release };
}

try {
  {
    const html = await (await fetch(BASE_URL)).text();
    check('slow parts are in the document as HTML', html.split(RATING).length === 7, `${html.split(RATING).length - 1} of 6${html.includes('data-server-rendered="true"') ? '' : ', and no HTML from Node at all'}`);
    check('each fallback comes before what replaces it', html.indexOf('Loading reviews…</p>') < html.search(RATING));
    check('nothing of the library\'s own is left in it', !html.includes('rsc-html'));
  }
  for (const [path, count] of [['/', 6], ['/compare', 2]]) {
    const { page, problems, release } = await held(path);
    const shown = page.locator('.card .rating:not(.muted)');
    // Safari draws nothing of a page with little text until all of it and its scripts are there, and React waits
    // for the first drawing. So on /compare the slow parts are not there before the scripts.
    const early = BROWSER !== 'webkit' || path === '/';
    if (early) {
      check(`${path}: slow parts appear before the app's script has loaded`, (await happens(shown.nth(count - 1).waitFor({ timeout: 6000 }))) && !(await page.evaluate(hydrated('.card'))));
      await page.evaluate(() => (window.__rating = document.querySelector('.card .rating')));
    }
    const told = [];
    page.on('console', (message) => message.text().includes('Safari shows nothing') && told.push(message.text()));
    release();
    // Not `waitForFunction`: the policy of /compare forbids that a page evaluates text.
    while (!(await page.evaluate(hydrated('.card .rating')))) await page.waitForTimeout(50);
    if (early) check(`${path}: React takes over those elements, it does not draw them again`, await page.evaluate(() => window.__rating === document.querySelector('.card .rating')));
    else check(`${path}: slow parts appear`, await happens(shown.nth(count - 1).waitFor({ timeout: 6000 })));
    // The app's page has enough text, and the other has not.
    if (process.env.MODE === 'development') check(`${path}: ${path === '/' ? 'no word about' : 'a note that'} Safari shows it late`, told.length === (path === '/' ? 0 : 1), told.join());
    await page.locator('.card .favorite').first().click();
    check(`${path}: no errors or warnings`, problems.length === 0, problems.join(' | ').slice(0, 400));
    await page.close();
  }
  {
    const context = await browser.newContext({ javaScriptEnabled: false, userAgent: 'Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)' });
    const page = await context.newPage();
    await page.goto(BASE_URL);
    check('a crawler gets everything in its place', (await page.locator('.card .rating:not(.muted)').count()) === 6 && (await page.getByText('Loading reviews…').count()) === 0);
    await context.close();
  }
  {
    const page = await browser.newPage();
    const problems = watch(page);
    await page.goto(BASE_URL + '/compare');
    await page.waitForFunction(isHydrated, '.topbar');
    const requests = contentRequests(page);
    await page.getByRole('link', { name: 'All venues' }).click();
    check('navigation: the page comes first, with its fallbacks', await happens(page.getByText('Loading reviews…').first().waitFor({ timeout: 1500 })));
    const shown = page.locator('.card .rating:not(.muted)');
    await shown.first().waitFor();
    check('navigation: slow parts appear one by one', (await shown.count()) < 6);
    await shown.nth(5).waitFor();
    check('navigation: all of it is one request', requests.join() === 'inertia', requests.join());

    // Away again while the slow parts are still coming, and back.
    for (const name of ['Compare', 'All venues', 'Compare', 'All venues']) await page.getByRole('link', { name }).click();
    check('navigation: going away in the middle does no harm', await happens(shown.nth(5).waitFor({ timeout: 6000 })));
    requests.length = 0;
    await page.goBack();
    check('navigation: the back button shows a page with its slow parts', await happens(page.waitForFunction(() => document.querySelectorAll('.card .rating:not(.muted)').length === 2, null, { timeout: 6000 })));
    check('navigation: no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
    await page.close();
  }
} finally {
  await browser.close();
}
finish();
