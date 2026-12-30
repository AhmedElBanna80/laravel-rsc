// The title of a page, pages fetched in advance as far as they are ready, a form that
// navigates, raw HTML, and a number that is right before the answer. Run with ../run.sh.
import { BASE_URL, check, finish, happens, hydrated, launch, watch } from './support.mjs';

const browser = await launch();
const SLOW = Number(process.env.SLOW_PARTS ?? 1); // On a slow computer the answer takes longer too, and the page still half of that.
const isShell = (request) => request.headers()['x-rsc-shell'] === '1';

async function open(path = '/links', before = () => {}) {
  const page = await browser.newPage();
  const problems = watch(page);
  const shells = [];
  page.on('request', (request) => isShell(request) && shells.push(new URL(request.url()).search));
  await before(page);
  await page.goto(BASE_URL + path);
  await page.waitForFunction(hydrated('a, button'));
  await page.evaluate(() => (window.__same = true));
  return { page, problems, shells };
}
const seen = (page, selector) => page.locator(selector).count();
/** The visit itself, and not its shell, takes this long, or gets this answer. */
const visits = (page, answer) => page.route(/q=brugge/, (route) => (isShell(route.request()) ? route.continue() : answer(route)));
const later = (ms) => async (route) => {
  await new Promise((resolve) => setTimeout(resolve, ms));
  await route.continue().catch(() => {});
};

try {
  {
    const html = await (await fetch(BASE_URL + '/links')).text();
    const head = html.slice(0, html.indexOf('</head>'));
    check('the title from Rust is in the head, once, as text', head.includes('>Links &amp; &lt;/title&gt;&lt;b&gt;more</title>') && html.split('<title').length === 2, html.match(/<title.*?<\/title>/s)?.[0]);
    check('and the description', (head.match(/<meta [^>]*content="Every kind of &quot;link&quot;"/g) ?? []).length === 1, head.match(/<meta [^>]*"description[^>]*>/)?.[0]);
    check('raw HTML is not escaped', html.includes('<div class="raw"><em>From a CMS</em> $1</div>'));
    check('without scripts the form is an ordinary one', /<form[^>]*action="\/"/.test(html) && !/<form[^>]*method="post"/i.test(html), html.match(/<form[^>]*>/)?.[0]);
  }
  {
    const { page, problems } = await open();
    check('the browser keeps the title', (await page.title()) === 'Links & </title><b>more', await page.title());
    await page.getByLabel('Venue').fill('gent');
    await page.getByRole('button', { name: 'Find' }).click();
    check('a form goes to its address, on the same document', (await happens(page.waitForURL('**/?q=gent', { timeout: 5000 }))) && (await page.evaluate(() => window.__same === true)));
    check('the title and description leave with their page', (await happens(page.waitForFunction(() => !document.querySelector('meta[name=description]') && !document.title.startsWith('Links'), null, { timeout: 2000 }))), await page.title());
    check('title, form and raw HTML: no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
    await page.close();
  }
  {
    const { page, problems, shells } = await open('/links', (page) => visits(page, later(1200 * SLOW)));
    await page.waitForTimeout(800);
    check('a link in view: only its page is fetched, once, without its slow parts', shells.join() === '?q=brugge', shells.join());
    const start = Date.now();
    await page.getByRole('link', { name: 'Shell in advance' }).click();
    const shown = await happens(page.locator('.card').first().waitFor({ timeout: 900 * SLOW }));
    const took = Date.now() - start;
    check('the page is there long before the server has answered', shown && took < 600 * SLOW, `${took} ms; the answer takes ${1200 * SLOW} ms`);
    check('with fallbacks for its slow parts', (await seen(page, '.card .rating.muted')) > 0 && (await seen(page, '.card .rating:not(.muted)')) === 0);
    await page.evaluate(() => (document.querySelector('.card').__kept = true));
    check('the slow parts follow', await happens(page.waitForFunction(() => document.querySelector('.card .rating:not(.muted)') && !document.querySelector('.card .rating.muted'), null, { timeout: 6000 * SLOW })));
    check('in the same elements', await page.evaluate(() => document.querySelector('.card').__kept === true));
    check('shell: the same document, no errors or warnings', (await page.evaluate(() => window.__same === true)) && problems.length === 0, problems.join(' | ').slice(0, 400));
    await page.goBack();
    check('one entry in the history', await happens(page.waitForURL('**/links', { timeout: 3000 })));
    await page.close();
  }
  {
    // The visitor leaves before the page itself has come, and returns.
    const { page, problems } = await open('/links', (page) => visits(page, later(3000)));
    await page.waitForTimeout(800);
    await page.getByRole('link', { name: 'Shell in advance' }).click();
    await page.locator('.card').first().waitFor();
    await page.goBack();
    await page.waitForURL('**/links');
    // Before that, the title changes and changes back, as asked.
    await page.getByRole('link', { name: 'Shell in advance' }).waitFor();
    await page.unroute(/q=brugge/);
    await page.goForward();
    check('a shell from the history still gets its slow parts', await happens(page.waitForFunction(() => document.querySelector('.card .rating:not(.muted)') && !document.querySelector('.card .rating.muted'), null, { timeout: 6000 })));
    check('and no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
    await page.close();
  }
  {
    // An action forgets what was fetched before it.
    const { page } = await open('/guest-book');
    const count = async () => Number((await page.locator('.like').textContent()).replace(/\D/g, ''));
    const likes = await count();
    await page.route(/_rsc_action/, later(1000));
    await page.locator('.like').click();
    const start = Date.now();
    const optimistic = await happens(page.waitForFunction((n) => document.querySelector('.like').textContent.endsWith(`: ${n}`), likes + 1, { timeout: 800 }));
    check('useOptimistic: the new number shows before the answer', optimistic, `${Date.now() - start} ms; the answer takes 1000 ms`);
    await page.waitForFunction(() => document.querySelector('.like').dataset.returned && !document.querySelector('.like').disabled);
    check('and is still there after it', (await count()) >= likes + 1);
    await page.unroute(/_rsc_action/);
    await page.route(/_rsc_action/, (route) => new Promise((resolve) => setTimeout(resolve, 300)).then(() => route.fulfill({ status: 503, json: { message: 'Not now' } })));
    const now = await count();
    await page.locator('.like').click();
    await page.waitForFunction((n) => document.querySelector('.like')?.textContent.endsWith(`: ${n}`), now + 1, { timeout: 2000 }).catch(() => {});
    check('when the call fails, the number does not stay', await happens(page.waitForFunction((n) => !document.querySelector('.like')?.textContent.endsWith(`: ${n}`), now + 1, { timeout: 3000 })));
    await page.close();
  }
} finally {
  await browser.close();
}
finish();
