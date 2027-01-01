// The app behind a CDN that keeps what it may, and does not look at `Vary`, as many do not.
// Run with ../run.sh.
import { createServer, request as ask } from 'node:http';

import { BASE_URL, check, finish, happens, hydrated, launch, watch } from '../../venues/e2e/support.mjs';

const development = process.env.MODE === 'development';
const origin = new URL(BASE_URL);
const kept = new Map();
const log = [];
const cdn = createServer((request, response) => {
  const found = request.method === 'GET' && kept.get(request.url);
  if (found) {
    log.push(`hit ${request.url}`);
    response.writeHead(200, { ...found.headers, 'x-cdn': 'hit' });
    return response.end(found.body);
  }
  log.push(`${request.method} ${request.url}`);
  const onward = ask({ host: origin.hostname, port: origin.port, path: request.url, method: request.method, headers: { ...request.headers, host: origin.host } }, (answer) => {
    response.writeHead(answer.statusCode, { ...answer.headers, 'x-cdn': 'miss' });
    const pieces = [];
    answer.on('data', (piece) => (pieces.push(piece), response.write(piece)));
    answer.on('end', () => {
      response.end();
      const { 'transfer-encoding': _, ...headers } = answer.headers;
      if (request.method === 'GET' && answer.statusCode === 200 && /s-maxage=\d/.test(headers['cache-control'] ?? '')) kept.set(request.url, { headers, body: Buffer.concat(pieces) });
    });
  });
  onward.on('error', () => response.destroy());
  request.pipe(onward);
});
await new Promise((resolve) => cdn.listen(0, resolve));
const site = `http://localhost:${cdn.address().port}`;
const at = (path) => log.filter((line) => line.replace(/^\S+ /, '').split('?')[0] === path);

const browser = await launch();
try {
  const control = async (path) => (await fetch(BASE_URL + path)).headers.get('cache-control') ?? '';
  if (!development) check('a page that is the same for everyone', /^public, max-age=0, s-maxage=\d+, stale-while-revalidate=\d+$/.test(await control('/about')), await control('/about'));
  else check('nothing is kept while it is developed', /no-store/.test(await control('/about')), await control('/about'));
  check('not one with a part for the visitor', /^private, .*no-store/.test(await control('/welcome')), await control('/welcome'));

  {
    // A crawler gets a page with its slow parts in place, so this one has the visitor's name in it.
    const ann = (await browser.newContext()).request;
    await ann.get(`${BASE_URL}/as/Ann`);
    const own = await (await ann.get(`${site}/welcome`, { headers: { 'User-Agent': 'Googlebot/2.1' } })).text();
    const next = await (await fetch(`${site}/welcome`)).text();
    check('the CDN never gives one visitor what is for another', own.includes('Hello, Ann') && next.includes('Welcome') && !next.includes('Ann'), `${own.includes('Hello, Ann')} ${next.includes('Ann')}`);
  }

  const page = await browser.newPage();
  const problems = watch(page);
  await page.goto(`${site}/about`);
  await page.waitForFunction(hydrated('a'));
  const second = await browser.newPage();
  await second.goto(`${site}/about`);
  if (!development) check('the CDN answers the second visitor', at('/about').join() === 'GET /about,hit /about', at('/about').join());
  await second.waitForFunction(hydrated('a'));
  check('with a page that works', await happens(second.getByRole('heading', { name: 'About' }).waitFor({ timeout: 2000 })));
  await second.close();

  // The document is at `/about`. A visit must not get it.
  await page.getByRole('link', { name: 'The second story' }).click();
  await page.getByText('Hello, stranger.').waitFor();
  check('a visit through the CDN, with the visitor’s part', true);
  await page.getByRole('link', { name: 'About' }).click();
  check('a visit to a page that the CDN has as a document', await happens(page.locator('.made').and(page.getByText(/^Made \d+ times$/)).waitFor({ timeout: 5000 })), page.url());
  check('the address on screen is the page’s own', page.url() === `${site}/about`, page.url());
  check('no document was loaded for it', at('/about').at(-1).includes('_rsc='), at('/about').join());
  await page.reload();
  check('and a reload gets the document, not what the visit got', await happens(page.getByRole('heading', { name: 'About' }).waitFor({ timeout: 3000 })));

  check('through the CDN: no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 600));
} finally {
  await browser.close();
  cdn.closeAllConnections();
  cdn.close();
}
finish();
