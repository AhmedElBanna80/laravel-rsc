// The site as files, on a host that has nothing else. Run by run.sh, with the folder as its argument.
import { existsSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join } from 'node:path';

import { check, finish, happens, hydrated, launch, watch } from '../../venues/e2e/support.mjs';

const folder = process.argv[2];
const KINDS = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.xml': 'application/xml', '.txt': 'text/plain' };
/** As GitHub Pages and others do: `/set-up` is the file `set-up.html`, and what is not there is `404.html`. */
let hidden;
const host = createServer(({ method, url }, response) => {
  const path = decodeURIComponent(new URL(url, 'http://host').pathname);
  const file = [path, `${path}.html`, join(path, 'index.html')].map((name) => join(folder, name)).find((name) => path !== hidden && existsSync(name) && statSync(name).isFile());
  if (method !== 'GET') return void response.writeHead(405).end();
  const shown = file ?? join(folder, '404.html');
  response.writeHead(file ? 200 : 404, { 'Content-Type': KINDS[extname(shown)] ?? 'application/octet-stream' }).end(readFileSync(shown));
});
await new Promise((done) => host.listen(0, '127.0.0.1', done));
const origin = `http://127.0.0.1:${host.address().port}`;

const browser = await launch();
try {
  const page = await browser.newPage();
  const problems = watch(page);
  let documents = 0;
  page.on('request', (request) => (documents += request.isNavigationRequest() ? 1 : 0));
  const title = (text) => happens(page.locator('h1', { hasText: text }).waitFor({ timeout: 5000 }));

  const html = await (await fetch(origin)).text();
  check('the first page is in the HTML', /<h1[^>]*>Introduction</.test(html));
  await page.goto(origin);
  await page.waitForFunction(hydrated('a'));
  const chapters = await page.locator('.chapters a').allTextContents();
  let read = 1;
  for (const chapter of chapters.slice(1)) {
    await page.locator('.next [rel=next]').click();
    if (!(await title(chapter))) break;
    read++;
  }
  check('links lead through every chapter', read === chapters.length && read > 15, `${read} of ${chapters.length}`);
  check('without loading a document again', documents === 1, String(documents));
  await page.goBack();
  check('and back', await title(chapters.at(-2)));
  await page.goto(`${origin}/set-up`);
  check('each page can be the first', await title('Set up'));
  await page.reload();
  check('and be loaded again', (await title('Set up')) && new URL(page.url()).pathname === '/set-up', page.url());
  check('no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 600));

  // Its first click, after the browser asked for it in advance and got nothing.
  await page.goto(origin);
  await page.waitForFunction(hydrated('a'));
  const next = page.locator('.next [rel=next]');
  hidden = `${await next.getAttribute('href')}.json`;
  const nothing = page.waitForResponse((response) => new URL(response.url()).pathname === hidden && response.status() === 404);
  await next.hover();
  await nothing;
  await page.waitForTimeout(200);
  const before = documents;
  await next.click();
  check('a page without a file for visits is loaded by the browser, at the first click', (await title(chapters[1])) && documents === before + 1, page.url());

  await page.waitForFunction(hydrated('a'));
  await page.getByRole('searchbox').fill('neovim');
  await page.getByRole('searchbox').press('Enter');
  check('for what needs the server, the host says that it is not there', (await happens(page.waitForURL(/\/search\?q=neovim$/))) && (await happens(page.getByText(/not found/i).first().waitFor({ timeout: 5000 }))), page.url());
  check('the files of the app are there', (await (await fetch(`${origin}/sitemap.xml`)).text()).includes('<loc>'));
} finally {
  await browser.close();
  host.close();
}
finish();
