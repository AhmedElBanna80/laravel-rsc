// Can everyone use the pages of an example? Looks with axe-core at one page of each kind that links lead to, without signing in. Run
// by the run.sh of each example, with the addresses to start from. The checks of an example look at what opens: see `accessible`.
import { accessible, axe, barriers, BASE_URL, check, finish, happens, launch } from './support.mjs';

const browser = await launch();
const page = await browser.newPage();
const starts = process.argv.length > 2 ? process.argv.slice(2) : ['/'];
const todo = [...starts];
/** Pages that differ only in a number, or after the `?`, are of one kind. */
const kind = (path) => path.replace(/[?#].*/, '').replaceAll(/\d+/g, '1');
const seen = new Set();
let shown = 0;
while (todo.length > 0) {
  const path = todo.shift();
  if (seen.has(kind(path))) continue;
  seen.add(kind(path));
  // A link can also lead to a file, which a browser may save instead.
  const answer = await page.request.get(BASE_URL + path, { headers: { accept: 'text/html' } });
  const isPage = answer.headers()['content-type']?.includes('text/html');
  if (answer.ok() && !isPage && !starts.includes(path)) continue;
  const opened = answer.ok() && isPage && (await page.goto(BASE_URL + path))?.ok();
  if (!opened) check(`${path} opens`, false, String(answer.status()));
  if (!opened) continue;
  shown++;
  if (!(await happens(page.waitForLoadState('networkidle', { timeout: 10_000 })))) console.log(`INFO  ${path} was still loading`);
  const { pathname } = new URL(page.url());
  await accessible(page, pathname === path.replace(/[?#].*/, '') ? path : `${path}, which leads to ${pathname}`);
  for (const href of await page.$$eval('a[href]', (links) => links.map((link) => link.href))) {
    if (href.startsWith(`${BASE_URL}/`)) todo.push(href.slice(BASE_URL.length));
  }
  if (shown === 1) {
    // The line height: text that is higher than its line, as in WebKit, has no certain background.
    await page.evaluate(() => (document.body.innerHTML = '<main><img src="/x.png"><button></button><p style="color: #ccc; background: #fff; line-height: 2">pale</p></main>'));
    const found = (await barriers(page, axe)).found.map((one) => one.split(':')[0]);
    check('a page with faults does not pass', ['image-alt', 'button-name', 'color-contrast'].every((rule) => found.includes(rule)), found.join());
  }
}
check('there were pages', shown > 0);
console.log(`INFO  ${shown} pages`);
await browser.close();
finish();
