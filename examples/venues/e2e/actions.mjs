// Do Rust functions called from forms and buttons behave like Next.js's server
// actions? Run with ../run.sh.
import { BASE_URL, check, contentRequests, finish, happens, hydrated, info, launch, watch } from './support.mjs';

const PAGE = `${BASE_URL}/guest-book`;
const browser = await launch();
const context = await browser.newContext();

async function open(prepare = async () => {}) {
  const page = await context.newPage();
  page.setDefaultTimeout(8000);
  const problems = watch(page);
  const requests = contentRequests(page);
  page.on('request', (request) => request.url().endsWith('/_rsc/action') && requests.push('action'));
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
  check('one action is three requests', requests.join() === 'action,inertia,stream', requests.join());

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
    await page.evaluate(() => [...document.querySelectorAll('.notes li')].slice(-2).forEach((note) => note.querySelector('button').click()));
    const removed = await happens(shows(page, count));
    const calls = requests.filter((request) => request !== 'stream').join();
    check('two forms submitted at once are sent one after the other', removed && calls === 'action,inertia,action,inertia', calls);
    check('and neither fails', problems.length === 0, problems.join(' | ').slice(0, 400));
  }

  {
    // The slow part of a page is still on its way when an action refreshes it.
    let streams = 0;
    const { page, problems } = await open((page) =>
      page.route('**/guest-book', async (route) => {
        // Refreshes take longer than usual, so that the first version is seen.
        if (route.request().headers()['x-rsc-stream'] && ++streams > 1) await new Promise((resolve) => setTimeout(resolve, 600));
        await route.continue();
      }),
    );
    await page.waitForFunction(hydrated('.note-form'));
    await page.locator('.leave button').click();
    await page.waitForURL(`${BASE_URL}/`);
    await page.getByRole('link', { name: 'Guest book' }).click();
    await page.locator('.counting').waitFor();
    await page.waitForFunction(hydrated('.like'));
    await page.locator('.like').click();
    await page.waitForRequest((request) => !!request.headers()['x-rsc-stream']);
    const early = await happens(page.locator('.summary').waitFor({ timeout: 550 }));
    check('a refresh does not stop the slow parts of the page on screen', early);
    check('and the refresh arrives', await happens(page.waitForFunction(() => document.querySelector('.like').dataset.returned)));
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
    const instead = (answer) =>
      page.route(refreshes, (route) => (route.request().headers()['x-inertia'] ? route.fulfill(answer) : route.continue()));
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
    // Known limit: React reports a mismatch for <SubmitButton> here, and draws
    // it again. See "Limits" in the README.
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
    page.on('request', (request) => request.url().endsWith('/_rsc/action') && calls++);
    await notes(page).first().getByRole('button').click();
    release();
    const removed = await happens(shows(page, count - 1));
    check('a form submitted before React has started is sent once it has, one time', removed && calls === 1, `${calls} calls`);
    check('and the page works afterwards', await happens(page.locator('.like:not([disabled])').click()));
  }
} catch (error) {
  check('ran to the end', false, error.message.split('\n')[0]);
} finally {
  await browser.close();
}
finish();
