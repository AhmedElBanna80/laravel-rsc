// Pages that are stored: Next.js's static pages, partial prerendering, revalidation and draft
// mode. Run with ../run.sh.
import { BASE_URL, check, contentRequests, finish, happens, hydrated, launch, watch } from '../../venues/e2e/support.mjs';

const development = process.env.MODE === 'development';
const get = async (path, headers = {}) => {
  const start = performance.now();
  const response = await fetch(BASE_URL + path, { headers, redirect: 'manual' });
  const body = await response.text();
  return { headers: response.headers, body, time: Math.round(performance.now() - start) };
};
const made = (body) => body.match(/Made (?:<!-- -->)?(\d+)/)?.[1];

const browser = await launch();
try {
  {
    const first = await get('/stories/3');
    const second = await get('/stories/3', { Cookie: 'laravel_session=whatever' });
    check('the first visitor waits for the slow part', first.time > 1400 && /class="text">Photo/.test(first.body), `${first.time} ms`);
    if (!development) {
      check('the next one does not', second.headers.get('x-rsc-stored') === 'hit' && second.time < 200, `${second.time} ms`);
      check('and gets the same page', made(first.body) === made(second.body));
    }
    check('what is of a visitor has its fallback in the HTML', /class="who"[^>]*>Who are you\?/.test(second.body) && !second.body.includes('stranger'));
    check('no cookies with it', second.headers.get('set-cookie') === null);
    const nonce = (answer) => answer.headers.get('x-example-policy').match(/nonce-([^']+)/)[1];
    check('another nonce each time', nonce(first) !== nonce(second) && !second.body.includes('rsc-stored-nonce') && !second.body.includes(nonce(first)));
    check('Node left nothing in it', !second.body.includes('<!--rsc-html') && !/<script nonce="[A-Za-z0-9]{16}"/.test(second.body));
    const crawler = await get('/stories/3', { 'User-Agent': 'Googlebot/2.1' });
    check('a crawler gets all of it', crawler.body.includes('Hello, stranger'));
  }
  {
    const ann = (await browser.newContext()).request;
    await ann.get(`${BASE_URL}/as/Ann`);
    await ann.get(`${BASE_URL}/welcome`); // The first visitor, so the page is made now.
    const next = (await get('/welcome')).body;
    check('the first visitor is not in the page that is stored', next.includes('Made for everyone') && !next.includes('Ann'), next.match(/Made for [^<]*/)?.[0]);
  }
  const context = await browser.newContext();
  const page = await context.newPage();
  const problems = watch(page);
  const requests = contentRequests(page);
  await page.goto(BASE_URL + '/as/Ann');
  {
    await page.goto(BASE_URL + '/stories/3', { waitUntil: 'commit' });
    await page.locator('.who').waitFor();
    check('the visitor first sees the fallback', (await page.locator('.who').textContent()) === 'Who are you?');
    await page.waitForFunction(hydrated('.counter'));
    await page.locator('.counter').click();
    check('and the page already works', (await page.locator('.counter').textContent()) === 'Pressed 1');
    const text = page.locator('.text');
    // The slow text must not go back to its fallback while the visitor's own page comes in.
    await page.evaluate(() => {
      window.__lost = 0;
      new MutationObserver(() => (window.__lost += document.querySelector('.text')?.checkVisibility() ? 0 : 1)).observe(document.body, { childList: true, subtree: true, attributes: true });
    });
    check('then their own part comes', await happens(page.getByText('Hello, Ann.').waitFor({ timeout: 5000 })), await page.locator('.who').textContent());
    check('what was there stayed', (await page.evaluate(() => window.__lost)) === 0 && (await text.count()) === 1);
    check('also what the visitor did', (await page.locator('.counter').textContent()) === 'Pressed 1');
    check('one more request for it', requests.slice(-2).join() === 'document,inertia', requests.join());
  }
  {
    await page.getByRole('button', { name: 'I was there' }).click();
    check('an action with a sealed argument', await happens(page.getByText('Ann was at photo 3').waitFor({ timeout: 6000 })), await page.locator('.text').textContent());
    const after = await get('/stories/3');
    check('everyone gets the new page', after.body.includes('Ann was at photo 3'));
    const sealed = await page.content();
    check('nobody can read the argument', !/stories::write \[.{0,40}Ann/.test(sealed));
  }
  {
    await page.getByRole('link', { name: 'About' }).click();
    check('a visit to a page that is stored whole', await happens(page.getByRole('heading', { name: 'About' }).waitFor({ timeout: 3000 })));
    const before = requests.length;
    await get('/stories/2'); // Someone was there before.
    await page.getByRole('link', { name: 'The second story' }).click();
    if (!development) check('a visit gets the stored page at once', await happens(page.getByText('Photo 2 was taken').waitFor({ timeout: 700 })));
    check('and then the visitor’s part', await happens(page.getByText('Hello, Ann.').waitFor({ timeout: 5000 })));
    check('with two requests', requests.slice(before).join() === 'inertia,inertia', requests.slice(before).join());
    await page.goBack();
    await page.getByRole('heading', { name: 'About' }).waitFor();
    await page.goForward();
    check('also after going back and forth', await happens(page.getByText('Hello, Ann.').waitFor({ timeout: 5000 })));
  }
  {
    await get('/stories/1', { 'X-Inertia': 'true' });
    const inAdvance = happens(page.waitForResponse((response) => new URL(response.url()).pathname === '/stories/1' && response.request().headers()['x-rsc-shell'] !== undefined));
    await page.goto(BASE_URL + '/about');
    const link = page.getByRole('link', { name: 'The first story' });
    check('a link in view is fetched in advance', await inAdvance);
    await page.waitForTimeout(300);
    const before = requests.length;
    // The visit itself takes a second, so what is there before that was fetched in advance.
    const slowly = async (route) => {
      if (route.request().headers()['x-rsc-shell'] === undefined) await new Promise((resolve) => setTimeout(resolve, 1000));
      await route.continue();
    };
    const first = (url) => url.pathname === '/stories/1';
    await page.route(first, slowly);
    await link.click();
    check('a prefetched one is there at once', await happens(page.getByText('Photo 1 was taken').waitFor({ timeout: 700 })));
    check('its visitor’s part follows', await happens(page.getByText('Hello, Ann.').waitFor({ timeout: 5000 })));
    check('with one request', requests.slice(before).join() === 'inertia', requests.slice(before).join());
    await page.unroute(first, slowly);
  }
  {
    const about = async () => made(await (await page.goto(BASE_URL + '/about')).text());
    const [one, two] = [await about(), await about()];
    if (!development) check('stored', one === two, `${one} ${two}`);
    await page.goto(BASE_URL + '/preview/on');
    const [three, four] = [await about(), await about()];
    check('an editor sees it anew each time', three !== four, `${three} ${four}`);
    if (!development) check('and nobody else', made((await get('/about')).body) === one);
    await page.goto(BASE_URL + '/preview/off');
    if (!development) check('until draft mode is off', (await about()) === one);
  }
  check('stored pages: no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 600));
} finally {
  await browser.close();
}
finish();
