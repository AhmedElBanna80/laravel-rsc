// Do Rust functions called from forms and buttons behave like Next.js's server
// actions? Run with ../run.sh.
import { accessible, BASE_URL, BROWSER, check, contentRequests, finish, happens, hydrated, info, launch, sees, watch } from './support.mjs';

const PAGE = `${BASE_URL}/guest-book`;
const browser = await launch();
const context = await browser.newContext();

async function open(prepare = async () => {}) {
  const page = await context.newPage();
  page.setDefaultTimeout(8000);
  const problems = watch(page);
  const requests = contentRequests(page);
  await prepare(page);
  await page.goto(PAGE, { waitUntil: 'commit' });
  return { page, problems, requests };
}
const notes = (page) => page.locator('.notes li');
const shows = (page, count) => page.waitForFunction((n) => document.querySelectorAll('.notes li').length === n && document.querySelector('.summary')?.textContent.startsWith(`${n} `), count);

try {
  const html = await (await fetch(PAGE)).text();
  check('the internal mark never reaches the browser', !html.includes('rsc-action-'));

  const { page, problems, requests } = await open();
  await page.waitForFunction(hydrated('.note-form'));
  await page.locator('.summary').waitFor();
  const before = await notes(page).count();
  const add = page.getByRole('button', { name: 'Add note' });

  await add.click();
  check('useActionState receives Laravel\'s validation messages', (await page.locator('.note-form .error').textContent()) === 'The text field is required.');
  await accessible(page, 'a form with a message');

  await page.locator('.layout-counter').click();
  await page.evaluate(() => {
    window.__h1 = document.querySelector('h1');
    window.__flashes = 0;
    window.__early = 0;
    new MutationObserver(() => {
      if (document.querySelector('.counting')?.offsetParent) window.__flashes++;
      const list = document.querySelectorAll('.notes li').length;
      if (!document.querySelector('.summary')?.textContent.startsWith(`${list} `)) window.__early++;
    }).observe(document.body, { childList: true, subtree: true, attributes: true, characterData: true });
  });
  requests.length = 0;
  const text = 'Superb "food" $1 & </script> 100%';
  await page.locator('input[name=text]').fill(text);
  const started = performance.now();
  await add.click();
  check('useFormStatus shows the form as pending', await happens(page.locator('.note-form button', { hasText: 'Working' }).waitFor()));
  await page.waitForTimeout(150);
  check('it stays pending until the page is up to date', (await page.locator('.note-form button', { hasText: 'Working' }).count()) === 1);
  await shows(page, before + 1);
  info('from click to the new page', `${Math.round(performance.now() - started)} ms`);
  check('the page shows the new note, letter for letter', (await notes(page).last().locator('span').textContent()) === text);
  check('a Rust struct arrives as a prop, without its private fields', (await page.locator('.latest').textContent()) === `Latest, by a guest: ${text}` && html.includes('writtenBy') && !html.includes('reported'));
  check('fast and slow parts change together, without a fallback', (await page.evaluate(() => window.__flashes + window.__early)) === 0);
  await add.waitFor();
  check('the form is reset, as React does', (await page.locator('input[name=text]').inputValue()) === '');
  check('client state and page elements are kept', (await page.locator('.layout-counter').textContent()) === 'Layout clicks: 1' && (await page.evaluate(() => window.__h1 === document.querySelector('h1'))));
  check('one action is one request', requests.join() === 'action', requests.join());

  await page.locator('input[name=text]').fill('With a photo');
  await page.locator('input[name=photo]').setInputFiles({ name: 'garden.png', mimeType: 'image/png', buffer: Buffer.alloc(3000) });
  await add.click();
  await shows(page, before + 2);
  check('a file arrives with the other fields', (await notes(page).last().locator('.photo').textContent()) === 'garden.png, 3000 bytes');
  await notes(page).last().getByRole('button').click();
  await shows(page, before + 1);

  await notes(page).last().getByRole('button').click();
  await shows(page, before);
  check('a bound argument: <form action={remove_note.bind(id)}> removes that note', (await notes(page).filter({ hasText: 'Superb' }).count()) === 0);

  const likes = Number((await page.locator('.like').textContent()).replace(/\D/g, ''));
  await page.locator('.like').click();
  check('an event handler gets the value the function returned', await happens(page.waitForFunction((n) => document.querySelector('.like').textContent.includes(`: ${n}`) && document.querySelector('.like').dataset.returned === `${n}`, likes + 1)));

  await page.locator('.leave button').click();
  check('an action can redirect', await happens(page.waitForURL(`${BASE_URL}/`)));
  check('no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));

  {
    const { page, problems } = await open();
    await page.waitForFunction(hydrated('.fail'));
    await page.locator('.fail button').click();
    check('an action that fails: errorFallback, and the page around it stays', (await happens(page.locator('.failed').waitFor())) && (await page.locator('.topbar').count()) === 1);
    check('and the error is reported', problems.length > 0);
  }

  {
    // Two clicks at once. Each call sees the page that the one before it left.
    const { page, problems, requests } = await open();
    await page.waitForFunction(hydrated('.note-form'));
    await page.locator('.summary').waitFor();
    const count = await notes(page).count();
    for (const [added, text] of ['Twin 1', 'Twin 2'].entries()) {
      await page.locator('input[name=text]').fill(text);
      await page.getByRole('button', { name: 'Add note' }).click();
      await shows(page, count + added + 1);
      await page.getByRole('button', { name: 'Add note' }).waitFor();
    }
    requests.length = 0;
    let first = true;
    const held = (url) => url.pathname === '/guest-book';
    await page.route(held, async (route) => {
      if (first) {
        first = false;
        await new Promise((resolve) => setTimeout(resolve, 500));
      }
      await route.continue();
    });
    await page.evaluate(() => [...document.querySelectorAll('.notes li')].slice(-2).forEach((note) => note.querySelector('button').click()));
    await page.waitForTimeout(300);
    const waits = requests.join() === 'action';
    const removed = await happens(shows(page, count));
    const calls = requests.filter((request) => request !== 'stream').join();
    check('two forms submitted at once are sent one after the other', waits && removed && calls === 'action,action', calls);
    check('and neither fails', problems.length === 0, problems.join(' | ').slice(0, 400));
  }

  {
    // The slow part of a page is still on its way when an action refreshes it.
    const { page, problems } = await open();
    // A busy computer can be too late for the click. Then once more.
    let early = false;
    for (let time = 0; time < 3 && !early; time++) {
      await page.waitForFunction(hydrated('.note-form'));
      await page.locator('.leave button').click();
      await page.waitForURL(`${BASE_URL}/`);
      const counting = await sees(page, '.counting');
      await page.getByRole('link', { name: 'Guest book' }).click();
      if (time === 0) check('the slow part of a page has its fallback after a visit', await counting());
      await page.waitForFunction(hydrated('.like'));
      early = await page.evaluate(() => {
        document.querySelector('.like').click();
        return document.querySelector('.counting') !== null;
      });
    }
    check('an action is sent while slow parts are still on their way', early);
    check('it is answered', await happens(page.waitForFunction(() => document.querySelector('.like').dataset.returned)));
    check('and all slow parts are shown', (await happens(page.locator('.summary').waitFor())) && (await page.locator('.counting').count()) === 0);
    check('without errors', problems.length === 0, problems.join(' | ').slice(0, 400));
  }

  {
    // Whatever becomes of the refresh, the call itself has an answer.
    const { page } = await open();
    const answered = () => happens(page.waitForFunction(() => document.querySelector('.like').dataset.returned && !document.querySelector('.like').disabled));
    const ready = async () => {
      await page.waitForFunction(hydrated('.like'));
      await page.locator('.summary').waitFor();
    };
    await ready();
    await page.evaluate(() => document.addEventListener('inertia:before', (event) => event.preventDefault(), { once: true }));
    await page.locator('.like').click();
    check('a refresh that the app itself stops does not keep the action pending', await answered());

    const refreshes = (url) => url.pathname === '/guest-book';
    // Rust leaves the page out when it could not make it. The browser then asks.
    const instead = (answer) =>
      page.route(refreshes, async (route) => {
        const headers = route.request().headers();
        if (headers['x-rsc-action']) await route.fulfill({ headers: { 'X-Rsc-Action': '1' }, body: '{"result":5,"page":false}\n' });
        else if (headers['x-inertia']) await route.fulfill(answer);
        else await route.continue();
      });
    await page.reload();
    await ready();
    await instead({ status: 500, body: '<p>Out of order</p>' });
    await page.locator('.like').click();
    check('nor does a refresh that fails', await answered());

    await page.unroute(refreshes);
    await page.reload();
    await ready();
    await page.evaluate(() => (window.__old = true));
    await instead({ status: 409, headers: { 'X-Inertia-Location': PAGE, 'X-Inertia-Version': 'newer' }, body: '' });
    await page.locator('.like').click();
    check('when the app has a new version, the page is loaded again', await happens(page.waitForFunction(() => document.querySelector('.like') && !window.__old)));
  }

  {
    // The browser sends such a form itself, as it does without JavaScript.
    let release;
    const gate = new Promise((resolve) => (release = resolve));
    const { page } = await open((page) =>
      page.route(/\.(js|tsx)(\?|$)|@vite|@id/, async (route) => {
        await gate;
        await route.continue();
      }),
    );
    await notes(page).first().waitFor();
    const count = await notes(page).count();
    let calls = 0;
    page.on('request', (request) => request.method() === 'POST' && calls++);
    // Playwright's own click waits until Safari has drawn the page: after all of it and its scripts are there.
    const button = notes(page).first().getByRole('button');
    await (BROWSER === 'webkit' ? button.dispatchEvent('click') : button.click());
    release();
    const removed = await happens(shows(page, count - 1));
    check('a form submitted before React has started is sent, one time', removed && calls === 1, `${calls} calls`);
    check('and the page works afterwards', await happens(page.locator('.like:not([disabled])').click()));
  }

  {
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    page.setDefaultTimeout(8000);
    await page.goto(PAGE);
    const count = await notes(page).count();
    await page.getByRole('button', { name: 'Add note' }).click();
    check('without JavaScript: Laravel\'s validation messages are shown', await happens(page.getByText('The text field is required.').waitFor()));
    await page.locator('input[name=text]').fill('Without JavaScript & more');
    await page.locator('input[name=photo]').setInputFiles({ name: 'old.png', mimeType: 'image/png', buffer: Buffer.alloc(20) });
    await page.getByRole('button', { name: 'Add note' }).click();
    const added = notes(page).nth(count);
    check('without JavaScript: a form with useActionState and a file works', (await happens(added.waitFor())) && (await added.locator('span').textContent()) === 'Without JavaScript & more' && (await added.locator('.photo').textContent()) === 'old.png, 20 bytes');
    check('without JavaScript: the address is the page itself', page.url() === PAGE, page.url());
    await added.getByRole('button').click();
    await page.waitForLoadState();
    check('without JavaScript: a bound argument works', (await notes(page).count()) === count);
    await page.locator('.leave button').click();
    check('without JavaScript: an action can redirect', await happens(page.waitForURL(`${BASE_URL}/`)));
    await context.close();
  }

  {
    // The form is in a layout, so it is still there after a redirect, whatever becomes of the next page.
    const page = await context.newPage();
    page.setDefaultTimeout(8000);
    const thrown = [];
    page.on('pageerror', (error) => thrown.push(error.message));
    await page.goto(`${BASE_URL}/steps`);
    await page.waitForFunction(hydrated('.steps'));
    const send = async (text) => {
      await page.getByLabel('Say').fill(text);
      await page.getByRole('button', { name: 'Next' }).click();
      return Date.now();
    };
    const says = (text) => happens(page.locator('.steps output', { hasText: text }).waitFor());
    await send('Hello');
    check('a form in a layout has its state', await says('Hello'));
    await page.evaluate(() => {
      window.stop = (event) => (event.detail.visit.url.search === '?at=2' && ((window.stopped = true), event.preventDefault()));
      document.addEventListener('inertia:before', window.stop);
    });
    await send('');
    await page.waitForFunction(() => window.stopped);
    await page.waitForTimeout(300); // Long enough to lose it.
    check('which stays when the app stops the visit after a redirect', await says('Hello'), thrown.join(' | '));
    await send('Again');
    check('and the form keeps working', await says('Again'), thrown.join(' | '));
    await page.evaluate(() => document.removeEventListener('inertia:before', window.stop));
    const sent = await send('');
    const fails = await happens(page.locator('.failed').waitFor());
    const took = Date.now() - sent;
    check('a layout contains the failure of the next page, at once', fails && took < 5000, `${page.url()} after ${took} ms`);
    check('and its form keeps its state', await says('Again'), thrown.join(' | '));
    await send('Still here');
    check('and an action after that works', await says('Still here'), thrown.join(' | '));
    await page.goto(`${BASE_URL}/steps`);
    await page.waitForFunction(hydrated('.steps'));
    await page.getByRole('button', { name: 'To the third' }).click();
    await page.waitForURL('**/steps?at=3');
    await page.waitForTimeout(1200); // It takes two seconds.
    const waits = await page.evaluate(() => [document.querySelector('.steps button').disabled, document.querySelector('h1').textContent].join());
    check('the form cannot be sent again while a slow page is on its way', waits === 'true,Step 1', waits);
    check('which then comes', (await happens(page.getByRole('heading', { name: 'Step 3, at last' }).waitFor())) && (await happens(page.waitForFunction(() => !document.querySelector('.steps button').disabled))));
    const again = Date.now();
    await page.getByRole('button', { name: 'To the fourth' }).click();
    const contained = await happens(page.getByText('This part is closed.').waitFor());
    check('a part of the next page that fails does not hold it back', contained && Date.now() - again < 5000, `${Date.now() - again} ms`);

    // Signed out in another tab: Laravel refuses the action, and the page itself leads to signing in, in the same layout.
    await page.goto(`${BASE_URL}/steps`);
    await page.waitForFunction(hydrated('.steps'));
    await send('Before');
    await says('Before');
    thrown.length = 0;
    await page.route('**/steps*', async (route) => {
      const request = route.request();
      if (request.method() === 'POST') return route.fulfill({ status: 401, json: { message: 'Unauthenticated.' } });
      const response = await route.fetch();
      await route.fulfill({ response, json: { ...(await response.json()), url: '/steps?at=5', props: { at: 5, errors: {} } } });
    });
    await send('');
    check('signing in can be in the same layout', await happens(page.getByRole('heading', { name: 'Step 5' }).waitFor()));
    await page.waitForTimeout(300); // Long enough to lose it.
    check('where the form keeps its state too', (await says('Before')) && thrown.length === 0, thrown.join(' | '));
    await page.close();
  }
} catch (error) {
  check('ran to the end', false, error.message.split('\n')[0]);
} finally {
  await browser.close();
}
finish();
