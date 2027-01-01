// The documentation site in a browser. Run by run.sh.
import { accessible, BASE_URL, BROWSER, check, finish, happens, launch } from '../../venues/e2e/support.mjs';

const browser = await launch();
try {
  const context = await browser.newContext({ baseURL: BASE_URL, viewport: { width: 1300, height: 800 } });
  const page = await context.newPage();
  const problems = [];
  page.on('console', (message) => ['error', 'warning'].includes(message.type()) && problems.push(message.text()));
  page.on('pageerror', (error) => problems.push(error.message));
  let documents = 0;
  page.on('request', (request) => (documents += request.isNavigationRequest() ? 1 : 0));
  const title = (text) => happens(page.locator('h1', { hasText: text }).waitFor({ timeout: 5000 }));

  await page.goto('/');
  check('the first page is the introduction', await title('Introduction'));
  // Each chapter, by the link at its end.
  const chapters = await page.locator('.chapters a').allTextContents();
  let read = 1;
  for (const chapter of chapters.slice(1)) {
    await page.locator('.next [rel=next]').click();
    if (!(await title(chapter))) break;
    read++;
  }
  check('the link at the end leads through every chapter', read === chapters.length && read > 15, `${read} of ${chapters.length}`);
  check('without loading a document again', documents === 1, String(documents));
  check('the last one has no next', (await page.locator('.next [rel=next]').count()) === 0);

  await page.getByRole('searchbox').fill('neovim');
  await page.getByRole('searchbox').press('Enter');
  check('the search finds sections', (await title('Search')) && /[?]q=neovim$/.test(page.url()) && (await page.locator('.found li').count()) > 0, page.url());
  await page.locator('.found a', { hasText: 'In your editor' }).first().click();
  check('and leads to their place', (await title('While you develop')) && (await happens(page.waitForFunction(() => {
    const { top } = document.getElementById('in-your-editor')?.getBoundingClientRect() ?? { top: -1 };
    return top >= 0 && top < 200;
  }, null, { timeout: 5000 }))), page.url());

  await page.goto('/set-up');
  if (BROWSER === 'chromium') { // The others have no such permission.
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    const code = page.locator('.code').first();
    await code.hover();
    await code.getByRole('button').click();
    check('code can be copied', (await happens(code.getByText('Copied').waitFor({ timeout: 2000 }))) && (await page.evaluate(() => navigator.clipboard.readText())) === (await code.locator('pre').textContent()));
    await accessible(page, 'code that was copied');
  }
  await page.setViewportSize({ width: 380, height: 700 });
  await accessible(page, 'a chapter on a telephone');
  const wide = [];
  for (const address of await page.locator('.chapters a').evaluateAll((links) => links.map((link) => link.pathname))) {
    await page.goto(address);
    if (await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)) wide.push(address);
  }
  check('every page fits a telephone', wide.length === 0, wide.join());
  check('no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 600));
  const map = await (await fetch(`${BASE_URL}/sitemap.xml`)).text();
  check('the sitemap has every chapter', map.match(/<loc>/g).length === chapters.length);
} finally {
  await browser.close();
}
finish();
