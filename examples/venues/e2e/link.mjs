// `<Link>` in an .rsx file. Run with ../run.sh.
import { BASE_URL, check, contentRequests, finish, happens, hydrated, launch, watch } from './support.mjs';

const browser = await launch();

async function open() {
  const page = await browser.newPage();
  const problems = watch(page);
  await page.goto(BASE_URL + '/links');
  await page.waitForFunction(hydrated('.links a'));
  await page.evaluate(() => (window.__same = true));
  return { page, problems, requests: contentRequests(page), link: (name) => page.getByRole('link', { name, exact: true }) };
}
const stays = (page) => page.evaluate(() => window.__same === true);
const cards = (page, count) => happens(page.waitForFunction((n) => document.querySelectorAll('.card .rating:not(.muted)').length === n, count, { timeout: 6000 }));

try {
  {
    const html = await (await fetch(BASE_URL + '/links')).text();
    check('links are in the HTML', html.includes('<a href="/">Plain</a>') && html.includes('href="https://example.com"'), html.match(/<ul class="links.*?<\/ul>/s)?.[0]);
    check('spread attributes, and one that wins over them', html.includes('<li id="last" title="Row">Spread</li>'));
  }
  for (const [name, count] of [['Plain', 6], ['Whole address', 6]]) {
    const { page, problems, requests, link } = await open();
    await link(name).click();
    check(`${name}: a visit in one request, on the same document`, (await cards(page, count)) && (await stays(page)) && requests.join() === 'inertia', requests.join());
    check(`${name}: no errors or warnings`, problems.length === 0, problems.join(' | ').slice(0, 300));
    await page.close();
  }
  {
    const { page, problems, requests, link } = await open();
    const fetched = happens(page.waitForRequest(/q=gent/, { timeout: 5000 })); // Before the pointer moves: afterwards can be too late.
    await link('Fetched in advance').hover();
    check('prefetch: the page is fetched while the pointer rests on the link', await fetched);
    await page.waitForTimeout(300);
    await link('Fetched in advance').click();
    check('prefetch: it is shown, with its slow parts, without another request', (await cards(page, 1)) && (await stays(page)) && requests.join() === 'inertia', requests.join());
    check('prefetch: no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 300));
    await page.close();
  }
  {
    const { page, problems, requests, link } = await open();
    await page.route('https://example.com/', (route) => route.fulfill({ contentType: 'text/html', body: '<h1>Elsewhere</h1>' }));
    const href = (name) => link(name).evaluate((a) => a.href);
    check('odd addresses are left to the browser, and do no harm', (await href('With spaces')) === 'https://example.com/spaced' && (await link('Not an address').count()) === 1 && problems.length === 0, problems.join(' | ').slice(0, 300));
    await link('Another site').hover();
    await page.waitForTimeout(300);
    check('another site: nothing is fetched in advance', requests.length === 0, requests.join());
    await link('Another site').click();
    check('another site: the browser goes there', await happens(page.getByText('Elsewhere').waitFor({ timeout: 3000 })));
    await page.close();
  }
} finally {
  await browser.close();
}
finish();
