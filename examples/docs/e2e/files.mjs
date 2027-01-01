// The site as files, on a host that has nothing else. Run by run.sh, with the folder as its argument, and the path that the
// host has it at, such as /laravel-rsc.
import { existsSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join } from 'node:path';

import { accessible, check, finish, happens, hydrated, launch, watch } from '../../venues/e2e/support.mjs';

const [folder, under = ''] = process.argv.slice(2);
const KINDS = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.xml': 'application/xml', '.txt': 'text/plain', '.svg': 'image/svg+xml' };
/** As GitHub Pages and others do: `/set-up` is the file `set-up.html`, and what is not there is `404.html`. */
let hidden;
const outside = [];
const host = createServer(({ method, url }, response) => {
  const whole = decodeURIComponent(new URL(url, 'http://host').pathname);
  // What is not in the folder is of another site.
  if (whole !== under && !whole.startsWith(`${under}/`)) {
    if (whole !== '/favicon.ico') outside.push(whole);
    return void response.writeHead(404).end('another site');
  }
  if (under && whole === under) return void response.writeHead(301, { Location: `${under}/` }).end();
  const path = whole.slice(under.length);
  const file = [path, `${path}.html`, join(path, 'index.html')].map((name) => join(folder, name)).find((name) => path !== hidden && existsSync(name) && statSync(name).isFile());
  if (method !== 'GET') return void response.writeHead(405).end();
  const shown = file ?? join(folder, '404.html');
  response.writeHead(file ? 200 : 404, { 'Content-Type': KINDS[extname(shown)] ?? 'application/octet-stream' }).end(readFileSync(shown));
});
await new Promise((done) => host.listen(0, '127.0.0.1', done));
const origin = `http://127.0.0.1:${host.address().port}${under}`;

const browser = await launch();
try {
  const page = await browser.newPage();
  const problems = watch(page);
  let documents = 0;
  // Not the address without a `/` at its end, which the host sends on.
  page.on('request', (request) => (documents += request.isNavigationRequest() && new URL(request.url()).pathname !== under ? 1 : 0));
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
  check('and be loaded again', (await title('Set up')) && new URL(page.url()).pathname === `${under}/set-up`, page.url());
  const loads = documents;
  await page.waitForFunction(hydrated('a'));
  const first = page.locator('.chapters a').first();
  await first.click();
  check('the first page too, by a link', (await title('Introduction')) && documents === loads, `${page.url()} ${documents - loads}`);
  await page.reload();
  check('and it can be loaded again', await title('Introduction'), page.url());
  const inText = page.locator(`article a[href^="${under}/"]:not(nav a)`).first();
  const target = await inText.getAttribute('href');
  await inText.click();
  check('a link in a text', (await happens(page.waitForURL(origin.slice(0, origin.length - under.length) + target))) && (await happens(page.locator('.chapters').waitFor())), `${target} ${page.url()}`);
  // Firefox 113 says that an SVG without a size of its own is 0 wide.
  check('a picture of `public`', await happens(page.evaluate(() => document.querySelector('header img').decode())));
  check('no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 600));

  // Its first click, after the browser asked for it in advance and got nothing.
  await page.goto(origin);
  await page.waitForFunction(hydrated('a'));
  const next = page.locator('.next [rel=next]');
  hidden = `${await next.getAttribute('href')}.json`.slice(under.length);
  const nothing = page.waitForResponse((response) => new URL(response.url()).pathname === under + hidden && response.status() === 404);
  await next.hover();
  await nothing;
  await page.waitForTimeout(200);
  const before = documents;
  await next.click();
  check('a page without a file for visits is loaded by the browser, at the first click', (await title(chapters[1])) && documents === before + 1, page.url());

  // The page of the app for what is not there, far from the folder that its files are in.
  const lost = await browser.newPage();
  const faults = watch(lost);
  await lost.goto(`${origin}/not/here`);
  const home = lost.getByRole('link', { name: 'To the first page' });
  await lost.waitForFunction(hydrated('a'));
  const styled = await home.evaluate((link) => getComputedStyle(link).textUnderlineOffset !== 'auto');
  check('an unknown address has the page of the app, with its scripts and styles', styled && (await lost.locator('h1').textContent()) === 'Not Found', lost.url());
  await accessible(lost, 'a page that is not there');
  check('and keeps its address', lost.url() === `${origin}/not/here`, lost.url());
  await lost.goto(`${origin}//old/page`);
  await lost.waitForFunction(hydrated('a'));
  check('also one with `//`', (await lost.locator('h1').textContent()) === 'Not Found' && lost.url() === `${origin}//old/page`, lost.url());
  await home.click();
  check('and its link leads to the first page', (await happens(lost.locator('.chapters').waitFor({ timeout: 5000 }))) && (await lost.locator('dialog, iframe').count()) === 0, lost.url());
  check('with no other errors than the 404s', faults.every((fault) => fault.includes('404')) && faults.length <= 2, faults.join(' | ').slice(0, 400));

  await page.waitForFunction(hydrated('a'));
  await page.getByRole('searchbox').fill('neovim');
  await page.getByRole('searchbox').press('Enter');
  check('for what needs the server, the host says that it is not there', (await happens(page.waitForURL(/\/search\?q=neovim$/))) && (await happens(page.getByText(/not found/i).first().waitFor({ timeout: 5000 }))), page.url());
  const sitemap = await (await fetch(`${origin}/sitemap.xml`)).text();
  check('the files of the app are there', sitemap.includes(`${under}/set-up</loc>`), sitemap.slice(0, 200));
  check('nothing is asked for outside the site', outside.length === 0, outside.join(' '));
} finally {
  await browser.close();
  host.close();
}
finish();
