// Components for scripts and frames of others: nothing is asked of them before the visitor agrees.
// Google is played by this file. Run with ../run.sh.
import { BASE_URL, check, finish, happens, hydrated, launch, watch } from '../../venues/e2e/support.mjs';

const browser = await launch();
try {
  const context = await browser.newContext();
  const page = await context.newPage();
  const problems = watch(page);
  const asked = [];
  await page.route(/^https:/, (route) => {
    asked.push(route.request().url());
    const script = route.request().resourceType() === 'script';
    return route.fulfill(script ? { contentType: 'text/javascript', body: 'window.__ran = (window.__ran ?? 0) + 1' } : { contentType: 'text/html', body: '<!DOCTYPE html><title>Theirs</title><p>Theirs</p>' });
  });
  const press = (name) => page.getByRole('button', { name }).click();
  const layer = (name) => page.evaluate((name) => (window[name] ?? []).map((entry) => (Object.prototype.toString.call(entry) === '[object Arguments]' ? [...entry].map(String) : entry)), name);
  const answers = (text) => happens(page.locator('.answers', { hasText: text }).waitFor({ timeout: 3000 }));

  await page.goto(`${BASE_URL}/outside`);
  await page.waitForFunction(hydrated('button'));
  await press('Count this');
  await page.waitForTimeout(300);
  check('before an answer nothing is asked of others', asked.length === 0 && (await answers('analytics not asked')) && (await layer('dataLayer')).length === 0 && (await layer('tags')).length === 0, asked.join(' '));

  const before = await page.locator('main').evaluate((main) => main.offsetHeight);
  await press('Show the map from Google');
  const map = page.locator('iframe[title="Google Maps"]');
  await map.waitFor();
  await page.waitForTimeout(300);
  check('one can be shown alone, in the same place', asked.join() === 'https://www.google.com/maps/embed/v1/place?key=KEY&q=Gent%2C+Belgium' && (await page.locator('main').evaluate((main) => main.offsetHeight)) === before, `${asked.join(' ')} ${before} ${await page.locator('main').evaluate((main) => main.offsetHeight)}`);

  await press('Refuse');
  await answers('analytics false, media false');
  await page.waitForTimeout(200);
  check('refused: still nothing', asked.length === 1);
  await press('Agree');
  await page.waitForFunction('window.__ran === 2', undefined, { timeout: 3000 }).catch(() => {});
  await page.locator('iframe[title="YouTube video"]').waitFor();
  const scripts = asked.filter((url) => url.includes('googletagmanager')).sort();
  check('agreed: the scripts run, and the video is there', scripts.join(' ') === 'https://www.googletagmanager.com/gtag/js?id=G-TEST https://www.googletagmanager.com/gtm.js?id=GTM-TEST&l=tags', scripts.join(' '));
  await press('Count this');
  const [ga, gtm] = [await layer('dataLayer'), await layer('tags')];
  check('Google Analytics gets its commands and events', ga.length === 3 && ga[0][0] === 'js' && ga[1].join() === 'config,G-TEST' && ga[2].slice(0, 2).join() === 'event,pressed', JSON.stringify(ga));
  check('and Tag Manager', gtm.map((entry) => entry.event ?? entry.page).join() === 'gtm.js,outside,pressed', JSON.stringify(gtm));

  await press('Refuse');
  await page.locator('iframe').nth(1).waitFor({ state: 'detached' });
  await press('Count this');
  check('taken back: no more events, and Google is silenced', (await layer('dataLayer')).length === 3 && (await layer('tags')).filter((entry) => entry.event === 'pressed').length === 1 && (await page.evaluate(() => window['ga-disable-G-TEST'])) === true);
  await press('Agree');
  await answers('analytics true');
  check('agreed again: told only once', (await layer('dataLayer')).length === 3 && (await page.evaluate(() => window['ga-disable-G-TEST'])) === false && (await page.evaluate(() => window.__ran)) === 2);

  const html = async () => (await (await context.request.get(`${BASE_URL}/outside`)).text()).replaceAll('<!-- -->', '');
  check('the server knows the answer, for the first HTML', (await html()).includes('analytics true, media not asked'));
  // As a browser that has forgotten the cookie of a script.
  await context.clearCookies({ name: 'rsc_consent' });
  check('without its cookie it does not', (await html()).includes('analytics not asked'));

  const other = await context.newPage();
  await other.route(/^https:/, (route) => route.abort());
  await other.goto(`${BASE_URL}/outside`);
  check('the answer is remembered', await happens(other.locator('.answers', { hasText: 'analytics true, media true' }).waitFor({ timeout: 3000 })));
  await other.getByRole('button', { name: 'Refuse' }).click();
  check('and holds in other tabs at once', await answers('analytics false'));
  check('the cookie is there again, with the last answer', (await html()).includes('analytics false'));

  // Several of the same, which come and go.
  const more = await browser.newPage();
  const wrong = watch(more);
  const theirs = [];
  const fake = (route) => (theirs.push(route.request().url()), route.fulfill(route.request().resourceType() === 'script' ? { contentType: 'text/javascript', body: '' } : { contentType: 'text/html', body: '<!DOCTYPE html><title>Theirs</title>' }));
  await more.route(/^https:/, fake);
  await more.route('**/their/**', fake);
  const click = (name) => more.getByRole('button', { name }).click();
  const off = (id) => more.evaluate((id) => window[`ga-disable-${id}`], id);
  const pushed = () => more.evaluate(() => (window.dataLayer ?? []).map((entry) => (Object.prototype.toString.call(entry) === '[object Arguments]' ? [entry[0], entry[0] === 'js' ? '' : entry[1], entry[2]?.analytics_storage, entry[2]?.ad_storage].filter(Boolean).join(' ') : (entry.event ?? entry.page))));
  const count = async (what) => (await pushed()).filter((entry) => entry === what).length;
  await more.goto(`${BASE_URL}/outside/more`);
  await more.waitForFunction(hydrated('button'));
  await more.waitForTimeout(200);
  check('an event from before the answer is not kept', (await pushed()).length === 0 && theirs.length === 0);
  await click('Agree');
  await more.waitForTimeout(200);
  const start = await pushed();
  check('two containers on one layer both start', start.filter((entry) => entry === 'gtm.js').length === 2 && start.includes('one') && start.includes('two') && !start.includes('event early'), start.join(', '));
  check("tags from a path on one's own site", theirs.includes(`${new URL(BASE_URL).origin}/their/gtm.js?id=GTM-1`), theirs.join(' '));

  await more.reload();
  await more.waitForFunction(hydrated('button'));
  await more.waitForTimeout(200);
  const again = await pushed();
  check('agreed earlier: an event of an effect that runs first is counted', again.filter((entry) => entry === 'event early').length === 1 && again.indexOf('config G-1') < again.indexOf('event early'), again.join(', '));
  await click('One counter less');
  await click('Count this');
  check('one of two counters is gone: events still go to the other', (await count('event pressed')) === 1 && (await count('pressed')) === 1);
  await click('One counter less');
  await click('Refuse');
  check('taken back where no counter is: all of them are silenced', (await off('G-1')) === true && (await off('G-2')) === true);
  check('and Tag Manager is told', (await count('consent update denied denied')) === 1, (await pushed()).join(', '));
  await click('Agree');
  check('and told again when the visitor agrees again, but not to advertisements', (await count('consent update granted denied')) === 1 && (await off('G-1')) === false);

  await more.evaluate(() => {
    Storage.prototype.setItem = () => {
      throw new DOMException('full', 'QuotaExceededError');
    };
  });
  const events = await count('pressed');
  await click('Refuse');
  await click('Count this');
  check('taken back with full storage: it holds', (await off('G-1')) === true && (await count('pressed')) === events && (await more.evaluate(() => localStorage.getItem('inertia-rsc:consent'))) === null);

  await click('Show the video from YouTube');
  await more.locator('iframe').waitFor();
  await click('Next video');
  check('one video is shown, the next one asks again', (await happens(more.getByRole('button', { name: 'Show the video from YouTube' }).waitFor({ timeout: 2000 }))) && !theirs.some((url) => url.includes('/two')), theirs.join(' '));
  // YouTube's player asks for these, and Firefox does not know them.
  const others = (all) => all.filter((problem) => !/Skipping unsupported feature name “(autoplay|encrypted-media)”/.test(problem));
  check('no errors or warnings in these', others(wrong).length === 0, others(wrong).join(' | ').slice(0, 600));
  check('no errors or warnings', others(problems).length === 0, others(problems).join(' | ').slice(0, 600));
} finally {
  await browser.close();
}
finish();
