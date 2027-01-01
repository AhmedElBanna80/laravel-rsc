// Hooks for navigation, parts that fail with a status, redirects from a component, scripts,
// code that is loaded later, and a connection that is gone. Run with ../run.sh.
import { BASE_URL, BROWSER, check, finish, happens, hydrated, isOldest, launch, sees, watch } from '../../venues/e2e/support.mjs';

const browser = await launch();
async function open(path, before = () => {}) {
  const page = await browser.newPage();
  const problems = watch(page);
  await before(page);
  await page.goto(BASE_URL + path);
  await until(page, hydrated('a, button'));
  await page.evaluate(() => (window.__same = true));
  return { page, problems };
}
/** Not `waitForFunction`, which a Content-Security-Policy can stop. */
async function until(page, code, timeout = 5000) {
  for (const end = Date.now() + timeout; Date.now() < end; await page.waitForTimeout(20)) if (await page.evaluate(code)) return true;
  return false;
}
const same = (page) => page.evaluate(() => window.__same === true);
const text = (page, selector) => page.locator(selector).textContent();
const shows = (page, selector, wanted) => happens(page.locator(selector, { hasText: wanted }).first().waitFor({ timeout: 5000 }));

try {
  {
    const { page, problems } = await open('/tour/inside/hall%20way?floor=1&floor=2');
    const where = async () => JSON.parse(await text(page, '.where'));
    let now = await where();
    check('the hooks know the address', now.path === '/tour/inside/hall%20way' && now.query.floor === '2' && now.params.section === 'inside' && now.params.item === 'hall way' && now.segments.join('|') === 'inside|hall way', JSON.stringify(now));
    const html = await (await fetch(BASE_URL + '/tour/inside/hall%20way?floor=1')).text();
    check('also in the first HTML', html.includes('&quot;item&quot;:&quot;hall way&quot;'));
    await page.getByRole('button', { name: 'Push' }).click();
    await shows(page, '.where', 'garden');
    now = await where();
    check('push: another address, the same document', now.params.item === 'garden' && now.query.a === '1' && (await same(page)));
    await page.getByRole('button', { name: 'Replace' }).click();
    await shows(page, '.where', 'shed');
    await page.getByRole('button', { name: 'Back' }).click();
    check('replace leaves no entry, back goes one back', (await shows(page, '.where', 'hall')) && page.url().includes('hall'), page.url());
    await page.getByRole('link', { name: 'Locked' }).click();
    await page.waitForTimeout(300);
    check('`onNavigate` can stop a visit', page.url().includes('hall'), page.url());

    await page.route(/bedroom/, async (route) => (await new Promise((done) => setTimeout(done, 600)), route.continue()));
    await page.evaluate(() => {
      const start = document.startViewTransition;
      document.startViewTransition = function (...args) {
        const transition = start.apply(this, args);
        setTimeout(() => (window.__types = [...(transition.types ?? [])]));
        return transition;
      };
    });
    const pending = await sees(page, '.pending');
    await page.getByRole('link', { name: 'Bedroom' }).click();
    check('a link knows that its page is on its way', await pending());
    await shows(page, '.where', 'bedroom');
    check('and when it is there', await happens(page.locator('.pending').waitFor({ state: 'detached', timeout: 2000 })));
    const types = await page.evaluate(() => ('types' in (window.ViewTransition?.prototype ?? {}) ? window.__types?.join() : 'not in this browser'));
    check('the change has the type for CSS', types === 'forwards' || (types === 'not in this browser' && isOldest), types);
    check('hooks: no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
    await page.close();
  }
  for (const [what, expected, noindex] of [['missing', '404 with an id', 1], ['forbidden', '403 with an id', 0], ['broken', 'no status with an id', 0]]) {
    const { page } = await open(`/parts/${what}`);
    check(`${what}, after the page was sent: the boundary has the status`, await shows(page, '.caught', expected), await text(page, '.caught').catch(() => 'nothing'));
    check(`${what}: ${noindex ? 'kept out of' : 'not hidden from'} search engines`, (await page.locator('meta[name=robots][content=noindex]').count()) === noindex);
    await page.getByRole('link', { name: 'Another one' }).click();
    check(`${what}: another page takes the failure away`, (await shows(page, '.fine', 'fine')) && (await page.locator('meta[name=robots]').count()) === 0);
    await page.close();
  }
  {
    const statuses = [];
    for (const what of ['missing', 'forbidden', 'broken', 'moved', 'fine']) {
      const { status, headers } = await fetch(`${BASE_URL}/at-once/${what}`, { redirect: 'manual' });
      statuses.push(`${status}${headers.get('location') ?? ''}`);
    }
    check('before the page is sent, the status is that of the page', statuses.join() === '404,403,500,303/tour/inside/hall,200', statuses.join());
    const { page } = await open('/parts/moved');
    check('after that, a redirect is a visit', (await happens(page.waitForURL('**/tour/inside/hall', { timeout: 5000 }))) && (await same(page)), page.url());
    await page.close();
  }
  {
    const html = await (await fetch(BASE_URL + '/scripts')).text();
    const nonce = html.match(/<script[^>]*nonce="([^"]+)"/)?.[1];
    const early = html.match(/<script[^>]*early\.js[^>]*>/)?.[0] ?? '';
    check('an early script is in the HTML, with the nonce', early.includes(`nonce="${nonce}"`) && !html.includes('rsc-nonce'), early);
    const late = html.match(/<script[^>]*late\.js[^>]*>/)?.[0] ?? '';
    check('so is one of a slow part, when that arrives', late.includes(`nonce="${nonce}"`), late);
    check('code for the browser only is not in the HTML', html.includes('Loading the map…') && !html.includes('Map of') && html.includes('A legend'));
    const { page, problems } = await open('/scripts');
    await until(page, () => window.__order?.includes('idle'));
    const order = await page.evaluate(() => window.__order);
    check('each script runs once, the early one first, the lazy one last', order[0] === 'early' && ['early', 'after', 'own', 'inline <b>&', 'idle'].every((name) => order.filter((other) => other === name).length === 1) && order.at(-1) === 'idle', order.join());
    check('the script of the slow part has run, once', await happens(page.waitForFunction(() => window.__late === 1)));
    check('`onReady` and `onError`', await shows(page, '.own', /ready.*one failed/), await text(page, '.own'));
    check('the map is there in the browser', await shows(page, '.map', 'Map of 3'));
    check('a part whose code came later has the newest props', await shows(page, '.state', 'Its state: ready'), await text(page, '.state'));
    check('web vitals are reported', await shows(page, '.vitals', /FCP.*TTFB/), await text(page, '.vitals'));
    await page.getByRole('link', { name: 'Photos' }).click();
    await shows(page, 'h1', 'Photos');
    await page.goBack();
    await shows(page, 'h1', 'Scripts');
    await page.waitForTimeout(500);
    check('back on the page, no script runs again', (await page.evaluate(() => window.__order.length)) === order.length, (await page.evaluate(() => window.__order)).join());
    const others = problems.filter((problem) => !/gone\.js|404/.test(problem));
    check('scripts: no errors or warnings', others.length === 0, others.join(' | ').slice(0, 600));
    await page.close();
  }
  {
    const { page } = await open('/parts/fine');
    const context = page.context();
    await context.setOffline(true);
    // The old Playwright sets `navigator.onLine` in Firefox, and does not send the event that belongs to it.
    if (isOldest && BROWSER === 'firefox') await page.evaluate(() => dispatchEvent(new Event('offline')));
    check('the page knows that the connection is gone', await shows(page, '[role=status]', 'offline'));
    await page.getByRole('link', { name: 'Another one' }).click();
    await page.evaluate(() => (window.__gone = true));
    await page.waitForTimeout(700);
    check('a visit waits', (await shows(page, '[role=status]', 'offline')) && (await same(page)));
    let documents = 0;
    page.on('request', (request) => (documents += request.isNavigationRequest() ? 1 : 0));
    const answered = page.waitForResponse((response) => response.request().headers()['x-inertia'] === 'true', { timeout: 6000 });
    await context.setOffline(false);
    check('and goes on when it is back', (await happens(answered)) && (await happens(page.locator('[role=status]').waitFor({ state: 'detached', timeout: 5000 }))) && documents === 0);
    await page.close();
  }
} finally {
  await browser.close();
}
finish();
