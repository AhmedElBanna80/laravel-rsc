// Does <Suspense> in an .rsx file behave as in Next.js? Fallbacks at once, then
// each slow part when it is ready. Run with ../run.sh.
import { alterVisits, APP_SCRIPT, BASE_URL, BROWSER, check, contentRequests, finish, happens, hydrated, info, isHydrated, launch, visitPlainly, watch } from './support.mjs';

const browser = await launch();
const FALLBACKS = '.availability > p, .rating.muted';
const SLOW = Number(process.env.SLOW_PARTS ?? 1); // The slow parts take this many times longer.
const REVIEWS = '.rating:not(.muted)';
// The slow parts are there, and React has taken over: a click before that loads a page the ordinary way.
const loaded = async (page) => {
  await page.waitForFunction(([slow, done]) => !document.querySelector(slow) && document.querySelector(done), [FALLBACKS, REVIEWS]);
  await page.waitForFunction(isHydrated, '.topbar'); // Not as text: the policy of /compare forbids that.
};

async function open(path, prepare = async () => {}) {
  const page = await (await browser.newContext()).newPage();
  page.setDefaultTimeout(8000);
  const problems = watch(page);
  const requests = contentRequests(page);
  await prepare(page);
  await page.goto(BASE_URL + path, { waitUntil: 'commit' });
  return { page, problems, requests };
}

const groups = {
  async 'the response of a first visit'() {
    await (await fetch(BASE_URL)).text(); // Warm up.
    const started = performance.now();
    const response = await fetch(BASE_URL);
    const text = new TextDecoder();
    const pieces = [];
    for await (const chunk of response.body) pieces.push({ at: performance.now() - started, text: text.decode(chunk, { stream: true }) });
    const html = pieces.map((piece) => piece.text).join('');
    const total = performance.now() - started;
    const first = pieces[0];
    const moments = new Set(pieces.map((piece) => Math.round(piece.at / 100))).size;
    check('first bytes do not wait for the slow parts', total - first.at > 1000 * SLOW, `${Math.round(first.at)} of ${Math.round(total)} ms`); // The slowest takes 1500 ms × SLOW.
    check('the first piece holds the fast parts, client components and fallbacks',
      ['Kasteel Ter Hooie</h2>', 'Add Kasteel Ter Hooie to favorites', 'Loading reviews…</p>', 'Checking availability'].every((part) => first.text.includes(part)));
    check('the first piece does not hold the slow parts', !first.text.includes('★') && !first.text.includes('Free this weekend'));
    check('the same response later carries the slow parts, one by one', html.includes('★') && html.includes('Free this weekend') && moments >= 4 && total > 1400 * SLOW, `${moments} moments, ${Math.round(total)} ms`);
    check('the document is complete HTML', html.trimEnd().endsWith('</html>'));
  },

  async 'a first visit, then a navigation'() {
    const { page, problems, requests } = await open('/', (page) =>
      page.addInitScript(([slow, done]) => {
        window.__seen = [];
        new MutationObserver(() => {
          const visible = (selector) => [...document.querySelectorAll(selector)].filter((el) => el.offsetParent !== null).length;
          const now = { waiting: visible(slow), reviews: visible(done), free: visible('.availability h2') };
          const last = window.__seen.at(-1);
          if (JSON.stringify({ ...last, t: 0 }) !== JSON.stringify({ ...now, t: 0 })) window.__seen.push({ ...now, t: Math.round(performance.now()) });
        }).observe(document, { childList: true, subtree: true });
      }, [FALLBACKS, REVIEWS]),
    );
    const arrivals = () => page.evaluate(() => window.__seen.filter((s) => s.reviews || s.free));
    await page.locator('.card').first().waitFor();
    await page.evaluate(() => (window.__before = ['h1', '.card', 'button.favorite'].map((s) => [s, document.querySelector(s)])));
    await page.waitForFunction(hydrated('button.favorite'));
    const waiting = await page.locator(FALLBACKS).count();
    check('the page is hydrated while slow parts are still on their way', waiting > 0, `${waiting} waiting`);
    await page.getByRole('button', { name: 'Add Kasteel Ter Hooie to favorites' }).click();
    await page.locator('.layout-counter').click();
    await loaded(page);
    const seen = await arrivals();
    // Firefox draws a page a little later, so more parts are there at first.
    check('slow parts appear one by one', seen.length >= (BROWSER === 'firefox' ? 3 : 4) && seen.at(-1).t - seen[0].t > 500, seen.map((s) => `${s.t} ms: ${s.reviews} reviews`).join(', '));
    check('every fallback is replaced', (await page.locator(REVIEWS).count()) === 6 && (await page.locator('.availability h2').count()) === 1);
    check('nothing else is rebuilt', await page.evaluate(() => window.__before.every(([s, node]) => node === document.querySelector(s))));
    check('what the visitor did meanwhile is kept',
      (await page.getByRole('button', { name: 'Remove Kasteel Ter Hooie from favorites' }).count()) === 1 && (await page.locator('.layout-counter').textContent()) === 'Layout clicks: 1');
    check('a first visit is one request', requests.join() === 'document', requests.join());

    requests.length = 0;
    await page.evaluate(() => (window.__seen = []));
    const started = performance.now();
    await page.getByRole('searchbox').fill('gent');
    await page.waitForFunction(() => document.querySelectorAll('.card').length === 1);
    info('navigation: the new list is visible', `${Math.round(performance.now() - started)} ms`);
    const during = await page.evaluate(([slow, done]) => [slow, done].map((s) => [...document.querySelectorAll(s)].map((el) => `${el.textContent}${el.offsetParent ? '' : ' (hidden)'}`)), [FALLBACKS, REVIEWS]);
    check('a navigation shows the new list at once, with fallbacks', during[0].length === 2 && during[1].every((text) => text.endsWith('(hidden)')), JSON.stringify(during));
    await loaded(page);
    const after = await arrivals();
    check('a navigation: slow parts appear one by one', after.length >= 2 && after.at(-1).t - after[0].t > 500);
    check('a navigation keeps client state',
      (await page.getByRole('button', { name: 'Remove Kasteel Ter Hooie from favorites' }).count()) === 1 && (await page.getByRole('searchbox').inputValue()) === 'gent' && (await page.locator('.layout-counter').textContent()) === 'Layout clicks: 1');
    check('a navigation is one request', requests.join() === 'inertia', requests.join());

    // Typing quickly: every visit but the last is overtaken.
    await page.getByRole('searchbox').fill('');
    await page.getByRole('searchbox').pressSequentially('brugge', { delay: 40 });
    await page.waitForFunction(() => document.querySelectorAll('.card').length === 2);
    await loaded(page);
    check('after quick typing the last search is shown, complete', (await page.locator('.card h2').allTextContents()).join() === 'Hoeve De Linde,Abdij Sint-Rita');
    check('no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
  },

  async 'two streaming props on one page, under a strict Content-Security-Policy'() {
    const { page, problems, requests } = await open('/compare');
    await loaded(page);
    const text = (await page.locator('.compare').textContent()) ?? '';
    check('each prop gets its own slow part', /Kasteel Ter Hooie.*★ 4\.8.*Hoeve De Linde.*★ 4\.6/.test(text), text);
    check('one request for both', requests.join() === 'document', requests.join());
    const policy = (await page.request.get(`${BASE_URL}/compare`)).headers()['content-security-policy'];
    check('the policy forbids inline scripts without the nonce', /script-src 'nonce-/.test(policy ?? ''), policy);

    // Refresh: as in Next.js, what is on screen stays until the new version is there.
    await page.getByRole('button', { name: 'Add Kasteel Ter Hooie to favorites' }).click();
    requests.length = 0;
    await page.evaluate((slow) => {
      window.__flashes = 0;
      new MutationObserver(() => (window.__flashes += [...document.querySelectorAll(slow)].filter((el) => el.offsetParent !== null).length)).observe(document, { childList: true, subtree: true, attributes: true });
      window.__renders = document.querySelector('.rendered').textContent;
    }, FALLBACKS);
    await page.getByRole('button', { name: 'Refresh' }).click();
    check('a refresh brings the new version', await happens(page.waitForFunction(() => document.querySelector('.rendered').textContent !== window.__renders)));
    check('a refresh shows no fallbacks and keeps client state', (await page.evaluate(() => window.__flashes)) === 0 && (await page.getByRole('button', { name: 'Remove Kasteel Ter Hooie from favorites' }).count()) === 1);
    check('a refresh is one request, for both props', requests.join() === 'inertia', requests.join());

    // A refresh that fails leaves the page as it is.
    await alterVisits(page, BASE_URL + '/compare', ([first]) => [first, '']);
    const reported = happens(page.waitForEvent('pageerror', { timeout: 5000 })); // Before the click: afterwards can be too late.
    await page.getByRole('button', { name: 'Refresh' }).click();
    check('a refresh that fails is reported, and what is on screen stays', (await reported) && (await page.locator(REVIEWS).count()) === 2 && (await page.locator('.error').count()) === 0);
    await page.unroute(BASE_URL + '/compare');
    problems.length = 0;

    // Back and forward.
    await page.getByRole('link', { name: 'All venues' }).click();
    await page.waitForFunction(() => document.querySelectorAll('.card').length === 6);
    requests.length = 0;
    await page.goBack();
    check('back shows the page, complete', await happens(page.locator('.compare').waitFor().then(() => loaded(page))));
    check('back asks only for the slow parts', requests.join() === 'stream', requests.join());
    await page.goForward();
    check('forward works too', await happens(page.waitForFunction(() => document.querySelectorAll('.card').length === 6).then(() => loaded(page))));
    check('no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
  },

  async 'using the page before React has started'() {
    const { page, problems } = await open('/', (page) =>
      page.route(APP_SCRIPT, async (route) => {
        await new Promise((resolve) => setTimeout(resolve, 900));
        await route.continue();
      }),
    );
    // Some rows arrive before the script does, others after it.
    await page.locator('input[name=q]').pressSequentially('ge');
    await page.waitForFunction(hydrated('input[name=q]'));
    await loaded(page);
    check('typed text and focus survive', await page.evaluate(() => document.activeElement?.value === 'ge'));
    check('rows from before and after the start are all shown', (await page.locator(REVIEWS).count()) === 6);
    check('no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
  },

  async 'responses that go wrong'() {
    const document = (alter) => (page) =>
      page.route(BASE_URL + '/compare', async (route) => {
        const response = await route.fetch();
        await route.fulfill({ response, body: alter(await response.text()) });
      });
    const shownError = (page, count) => happens(page.waitForFunction((n) => document.querySelectorAll('.error').length === n, count));
    {
      const { page, problems } = await open('/compare', document((html) => html.replace(/(\.push\(\[1,"\w+:)[^\n]*?(\\n"\]\))/, '$1E{\\"digest\\":\\"d1\\",\\"name\\":\\"Error\\",\\"message\\":\\"\\",\\"stack\\":[],\\"env\\":\\"Server\\"}$2')));
      check('a failed slow part: that content shows its error, the other one stays', (await shownError(page, 1)) && (await happens(page.getByText('Hoeve De Linde').waitFor())));
      check('a failed slow part is reported in the console', problems.length > 0);
    }
    {
      const { page } = await open('/compare', document((html) => html.slice(0, html.indexOf('(self.__rsc=')).replace(/<script[^>]*>$/, '')));
      check('a document that is cut off: an error instead of endless waiting', await shownError(page, 2));
    }
    const visitCompare = async (prepare) => {
      const opened = await open('/', prepare);
      await loaded(opened.page);
      opened.requests.length = 0;
      await opened.page.getByRole('link', { name: 'Compare' }).click();
      return opened;
    };
    const compare = BASE_URL + '/compare';
    const reloaded = (page) => happens(page.locator('.compare').waitFor().then(() => loaded(page)));
    const outdated = { status: 409, headers: { 'X-Inertia-Location': compare } };
    {
      const { page } = await visitCompare((page) => alterVisits(page, compare, ([first]) => [first, '']));
      check('a visit that is cut off: an error, and the page around it stays', (await shownError(page, 2)) && (await page.locator('.topbar').count()) === 1);
    }
    {
      const { page, problems } = await visitCompare(async (page) => {
        await page.addInitScript(() => document.addEventListener('inertia:networkError', () => (window.__failed = true)));
        await alterVisits(page, compare, ([first]) => [first.slice(0, 200)]);
      });
      check("a visit that is cut off in the middle of the page: Inertia's networkError event", (await happens(page.waitForFunction(() => window.__failed, null, { timeout: 3000 }))) && new URL(page.url()).pathname === '/', problems.join(' | ').slice(0, 300));
    }
    {
      const { page, requests } = await visitCompare((page) => page.route(compare, (route) => (route.request().headers()['x-inertia'] ? route.fulfill(outdated) : route.continue())));
      check('assets that are out of date: the page is loaded again, once', (await reloaded(page)) && requests.join() === 'inertia,document', requests.join());
    }
    {
      const { page } = await visitCompare((page) => page.route(compare, (route) => route.fulfill({ status: 500, contentType: 'text/html', body: '<p>Server on fire</p>' })));
      check("a visit that fails: Inertia's own window with the answer", await happens(page.frameLocator('dialog iframe').getByText('Server on fire').waitFor({ timeout: 3000 })));
    }
    // Without the extended client.
    {
      const { page, requests } = await visitCompare((page) => visitPlainly(page, compare));
      check("an app's own client: the slow parts come with a second request", (await reloaded(page)) && requests.join() === 'inertia,stream', requests.join());
    }
    {
      const { page } = await visitCompare((page) => visitPlainly(page, compare, { status: 500, body: 'no' }));
      check('a stream request that fails: an error, and the page around it stays', (await shownError(page, 2)) && (await page.locator('.topbar').count()) === 1);
    }
    {
      const { page, requests } = await visitCompare((page) => visitPlainly(page, compare, outdated));
      check('assets that are out of date by then: the page is loaded again, once', (await reloaded(page)) && requests.join() === 'inertia,stream,document', requests.join());
    }
  },
};

try {
  for (const [name, run] of Object.entries(groups)) {
    console.log(`\n${name}`);
    try {
      await run();
    } catch (error) {
      check(`${name}: ran to the end`, false, error.message.split('\n')[0]);
    }
  }
} finally {
  await browser.close();
}
finish();
