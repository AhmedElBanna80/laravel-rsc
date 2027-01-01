// Can everyone use the pages of an example? Looks at each page that links lead to, in light and dark, with axe-core. Run by the
// run.sh of each example, with the addresses to start from, which must open. The checks of an example look at what opens: see `accessible`.
import { accessible, barriers, BASE_URL, check, finish, happens, launch } from './support.mjs';

const browser = await launch();
const page = await browser.newPage();
const starts = process.argv.length > 2 ? process.argv.slice(2) : ['/'];
const todo = [...starts];
/** Pages that differ only in a number are of one kind. */
const kind = (path) => path.replace(/[?#].*/, '').replaceAll(/\d+/g, '1');
const seen = new Set();
let shown = 0;
while (todo.length > 0) {
  const path = todo.shift();
  if (seen.has(kind(path))) continue;
  seen.add(kind(path));
  // A link can also lead to a file.
  const answer = await page.goto(BASE_URL + path).catch(() => null);
  const opened = answer?.headers()['content-type']?.includes('text/html');
  if (starts.includes(path)) check(`${path} opens`, Boolean(opened) && answer.ok(), String(answer?.status()));
  if (!opened) continue;
  shown++;
  await happens(page.waitForLoadState('networkidle', { timeout: 5000 }));
  await accessible(page, path);
  await page.emulateMedia({ colorScheme: 'dark' });
  await accessible(page, `${path} in the dark`);
  await page.emulateMedia({ colorScheme: 'light' });
  if (shown === 1) {
    await page.evaluate(() => document.body.insertAdjacentHTML('beforeend', '<main><img src="/x.png"><button></button><p style="color: #ccc; background: #fff">pale</p></main>'));
    const found = (await barriers(page)).map((one) => one.split(':')[0]);
    check('a page with faults does not pass', ['image-alt', 'button-name', 'color-contrast'].every((rule) => found.includes(rule)), found.join());
  }
  for (const href of await page.$$eval('a[href]', (links) => links.map((link) => link.href))) {
    if (href.startsWith(`${BASE_URL}/`)) todo.push(href.slice(BASE_URL.length));
  }
}
console.log(`INFO  ${shown} pages`);
await browser.close();
finish();
