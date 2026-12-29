// What a visitor gets at once, and what a screen reader says: the announcer, the test helper
// `instant`, the warning about a page that waits, styles in the first HTML, a service for
// pictures, and the cause of a measurement. Run with ../run.sh.
import { instant } from 'inertia-rsc/playwright';

import { BASE_URL, check, finish, happens, hydrated, launch } from '../../venues/e2e/support.mjs';

const development = process.env.MODE === 'development';
const browser = await launch();
async function open(path) {
  const page = await browser.newPage();
  const said = [];
  page.on('console', (message) => ['warning', 'error'].includes(message.type()) && said.push(message.text()));
  page.on('pageerror', (error) => said.push(error.message));
  await page.goto(BASE_URL + path);
  await page.waitForFunction(hydrated('a, button, h1'));
  return { page, said };
}
const announced = (page, text) => happens(page.waitForFunction((text) => document.querySelector('rsc-announcer')?.shadowRoot.textContent === text, text, { timeout: 8000 }));
const announcement = (page) => page.evaluate(() => document.querySelector('rsc-announcer')?.shadowRoot.textContent);

try {
  {
    const { page, said } = await open('/about');
    check('nothing is announced for the first page', (await announcement(page)) === '');
    await page.getByRole('link', { name: 'The second story' }).click();
    check('a visit: the title', await announced(page, 'The story of Fjord'), await announcement(page));
    await page.goBack();
    check('back to a page without a title of its own: its heading', await announced(page, 'About'), await announcement(page));
    await page.goForward();
    check('and forward', await announced(page, 'The story of Fjord'), await announcement(page));
    check('nobody sees it', await page.evaluate(() => {
      const { width, height } = document.querySelector('rsc-announcer').shadowRoot.firstChild.getBoundingClientRect();
      return width <= 1 && height <= 1;
    }));
    check('announcer: no errors or warnings', said.length === 0, said.join(' | ').slice(0, 400));
    await page.close();
  }
  {
    const { page } = await open('/tour/inside/hall');
    await page.getByRole('button', { name: 'Replace' }).click();
    await page.locator('.where', { hasText: 'shed' }).waitFor();
    check('a visit that replaces the address, to a page with the same title', await announced(page, 'Tour'), await announcement(page));
    await page.close();
  }
  {
    const shell = (page) => page.waitForResponse((response) => /\/stories\/1(\?|$)/.test(response.url()) && response.request().headers()['x-rsc-shell'] !== undefined, { timeout: 8000 });
    const page = await browser.newPage();
    const fetched = shell(page);
    await page.goto(BASE_URL + '/about');
    await (await fetched).finished();
    await page.waitForTimeout(300);
    await instant(page, async () => {
      await page.getByRole('link', { name: 'The first story' }).click();
      check('`instant`: a prefetched shell is there', await happens(page.getByRole('heading', { name: 'Dunes' }).waitFor({ timeout: 2000 })));
      await page.waitForTimeout(800);
      check('and the visitor’s part is not', (await page.locator('.who').textContent()) === 'Who are you?', await page.locator('.who').textContent());
    });
    check('it follows after that', await happens(page.getByText('Hello, stranger.').waitFor({ timeout: 6000 })));
    await page.goto(BASE_URL + '/about');
    await page.waitForFunction(hydrated('a'));
    await instant(page, async () => {
      await page.getByRole('link', { name: 'The second story' }).click();
      check('without one the old page stays', !(await happens(page.getByRole('heading', { name: 'Fjord' }).waitFor({ timeout: 800 }))) && page.url().endsWith('/about'));
    });
    check('until the answer comes', await happens(page.getByRole('heading', { name: 'Fjord' }).waitFor({ timeout: 6000 })));
    await page.close();
  }
  {
    const { page, said } = await open('/waits/by-mistake');
    await page.locator('.slowly').waitFor();
    await page.waitForTimeout(200);
    if (development) {
      // React draws these in the Performance panel of the browser.
      const timed = await browser.newPage();
      await timed.addInitScript(() => {
        window.__tracks = [];
        console.timeStamp = (name, start, end, track, group) => group?.startsWith('Server Components') && window.__tracks.push([name, Math.round(start), Math.round(end)]);
      });
      await timed.goto(BASE_URL + '/photos/2');
      check('the browser knows how long a slow part took', await happens(timed.waitForFunction(() => window.__tracks.some(([name, start, end]) => name.includes('Exif') && end - start > 450 && end - start < 2000 && start >= 0), undefined, { timeout: 8000 })), JSON.stringify(await timed.evaluate(() => window.__tracks)));
      await timed.close();
    }
    if (development) check('a page that waits: the console says for what', said.length === 1 && /\/waits\/by-mistake could show nothing for \d{3} ms, until this was ready: `parts::Slowly`/.test(said[0]), said.join(' | '));
    else check('no such warning for visitors', said.length === 0 && !(await page.content()).includes('Slowly'), said.join(' | '));
    const other = await open('/waits/on-purpose');
    await other.page.waitForTimeout(200);
    check('nor when it waits on purpose', other.said.length === 0, other.said.join(' | '));
    await other.page.close();
    await page.close();
  }
  {
    const html = await (await fetch(BASE_URL + '/styled')).text();
    const [early, late] = [html.indexOf('.badge-early{'), html.indexOf('.badge-late{')];
    check('styles that a component makes are in the head', early > 0 && early < html.indexOf('</head>') && html.indexOf('.badge-early{', early + 1) === -1);
    check('those of a slow part come with it, before it', late > html.indexOf('<body') && late < html.indexOf('class="badge-late"'), `${late} ${html.indexOf('class="badge-late"')}`);
    const { page, said } = await open('/styled');
    await page.locator('.badge-late').waitFor();
    const color = (name) => page.locator(`.badge-${name}`).evaluate((element) => getComputedStyle(element).color);
    check('and they work', (await color('early')) === 'rgb(200, 0, 0)' && (await color('late')) === 'rgb(0, 0, 200)');
    const picture = await page.locator('#hosted').evaluate((image) => ({ srcset: image.srcset, src: image.getAttribute('src'), width: image.naturalWidth }));
    check('a picture from a service of the app', picture.srcset.startsWith('/images/dunes.jpg?width=384&quality=auto 1x, ') && picture.src === '/images/dunes.jpg?width=640&quality=auto', JSON.stringify(picture));
    check('styles: no errors or warnings', said.length === 0, said.join(' | ').slice(0, 400));
    await page.close();
  }
  {
    const { page } = await open('/scripts');
    check('a measurement tells what caused it', await happens(page.locator('.causes', { hasText: 'FCP' }).waitFor({ timeout: 5000 })), await page.locator('.causes').textContent());
    await page.close();
  }
} finally {
  await browser.close();
}
finish();
