// The team app in a real browser: signing in, roles, forms, and all of it without JavaScript.
import { accessible, BASE_URL, check, finish, happens, isHydrated, launch, watch, watchesFor } from '../../venues/e2e/support.mjs';
import { linkFor } from './mail.mjs';

const browser = await launch();
const signIn = async (page, name, password = 'password') => {
  await page.getByLabel('Email').fill(`${name}@example.com`);
  await page.getByLabel('Password').fill(password);
  await page.getByRole('button', { name: 'Sign in' }).click();
};
try {
  const context = await browser.newContext({ viewport: { width: 900, height: 400 } });
  const page = await context.newPage();
  page.setDefaultTimeout(8000);
  const problems = watch(page);
  const main = page.locator('main:visible');
  const sees = (text) => happens(main.getByText(text, { exact: true }).first().waitFor());
  const button = (name) => main.getByRole('button', { name, exact: typeof name === 'string' && /\d$/.test(name) });

  await page.goto(`${BASE_URL}/teams/1`);
  check('a guest is asked to sign in', new URL(page.url()).pathname === '/sign-in', page.url());
  await page.waitForFunction(isHydrated, 'form button'); // What is typed before that, React does not know.
  await signIn(page, 'robin', 'wrong');
  check('a wrong password is a message in the form', await sees('These credentials do not match our records.'));
  await accessible(page, 'a form with a message');
  check('and the email is still there', (await page.getByLabel('Email').inputValue()) === 'robin@example.com');
  await signIn(page, 'robin');
  check('signing in leads to the page that was asked for', await happens(page.waitForURL('**/teams/1')));
  check('slow parts come later', await sees('Editor'));

  await main.getByLabel('New task').fill('Buy seeds');
  await button('Add').first().click();
  check('a new task is on the page', await happens(main.locator('.task', { hasText: 'Buy seeds' }).waitFor()));
  check('and the form is empty again', (await main.getByLabel('New task').inputValue()) === '');
  await button('Add').first().click();
  check('a task needs a title', await happens(main.locator('.line .error').waitFor()));
  await accessible(page, 'a team, with an error');
  await button('Finish Buy seeds').click();
  check('it can be finished', await happens(button('Open Buy seeds').waitFor()));
  await button('Remove Buy seeds').click();
  check('and removed', await happens(main.locator('.task', { hasText: 'Buy seeds' }).waitFor({ state: 'detached' })));

  // The list of teams has no slow parts and nothing live: only the action itself makes it old.
  await page.locator('.bar:visible a').first().click();
  await page.getByRole('heading', { name: 'Your teams' }).waitFor();
  await accessible(page, 'the list of teams');
  const team = main.locator('.teams li', { has: page.locator('a[href="/teams/1"]') });
  const open = Number(/(\d+) open/.exec(await team.textContent())[1]);
  await team.getByRole('link').click();
  await main.getByLabel('New task').fill('Buy seeds');
  await button('Add').first().click();
  await main.locator('.task', { hasText: 'Buy seeds' }).waitFor();
  await page.goBack();
  check('back after an action: a page without slow parts has the change', await happens(team.getByText(`${open + 1} open`).waitFor()), await team.textContent());
  await page.goForward();
  await button('Remove Buy seeds').click();
  await main.locator('.task', { hasText: 'Buy seeds' }).waitFor({ state: 'detached' });

  // The next rows come while scrolling. This one asks slowly, and an action comes in between.
  const rows = main.locator('.task');
  const more = main.getByRole('link', { name: 'Show more tasks' });
  const steps = await page.evaluate(() => history.length);
  check('a long list starts short', (await rows.count()) === 20 && !page.url().includes('?'), `${await rows.count()} ${page.url()}`);
  await main.evaluate(() => (document.querySelector('.people').here = true));
  const asked = [];
  page.on('request', (request) => asked.push(request.url().replace(/.*\?/, '')));
  // The server's answer is from before the action below, and arrives after the action's own page.
  let made, answer;
  const isMade = new Promise((resolve) => (made = resolve));
  const held = new Promise((resolve) => (answer = resolve));
  const slowly = async (route) => {
    const response = await route.fetch();
    made();
    await held;
    await route.fulfill({ response }).catch(() => {}); // Nobody may want it any more.
  };
  await page.route('**/teams/1?rows=40', slowly);
  await more.scrollIntoViewIfNeeded();
  check('it says that more is on its way', await happens(main.locator('.more[data-loading]').waitFor()));
  const twentieth = (await rows.nth(19).getByRole('link').textContent()).trim();
  await Promise.race([isMade, page.waitForTimeout(10_000)]);
  await button(`Open ${twentieth}`).click();
  await happens(button(`Finish ${twentieth}`).waitFor()); // The action's own page is on screen.
  const undone = await watchesFor(page, `[aria-label="Open ${twentieth}"]`); // Also when a newer answer soon corrects it.
  answer();
  check('an action meanwhile is not undone by the older answer', await happens(page.waitForFunction(() => document.querySelectorAll('.task').length >= 40)) && !(await undone()) && await button(`Finish ${twentieth}`).isVisible());
  await page.unroute('**/teams/1?rows=40', slowly);
  await rows.last().scrollIntoViewIfNeeded();
  check('and the rest while scrolling on, until there is no more', await happens(page.waitForFunction(() => document.querySelectorAll('.task').length === 45)) && await happens(more.waitFor({ state: 'detached' })), String(await rows.count()));
  check('each step asks once', asked.filter((query) => query === 'rows=60').length === 1, asked.join());
  check('the rest of the page stayed as it was', await main.evaluate(() => document.querySelector('.people')?.here === true));
  check('the address has it, and the back button leaves the list', page.url().endsWith('?rows=60') && (await page.evaluate(() => history.length)) === steps, page.url());
  const lastOne = (await rows.last().getByRole('link').textContent()).trim();
  await rows.last().scrollIntoViewIfNeeded();
  const at = await page.evaluate(() => scrollY);
  await button(`Open ${lastOne}`).click();
  check('an action on the last row leaves the visitor there', await happens(button(`Finish ${lastOne}`).waitFor()) && (await rows.count()) === 45 && Math.abs((await page.evaluate(() => scrollY)) - at) < 5);
  await page.evaluate(() => scrollTo(0, 0));
  await page.locator('.bar:visible a').first().click();
  await page.getByRole('heading', { name: 'Your teams' }).waitFor();
  await page.goBack();
  check('and going back to it has all rows', await happens(page.waitForFunction(() => document.querySelectorAll('.task').length === 45)));

  // Another tab signs out, and this one does not know.
  const other = await context.newPage();
  await other.goto(BASE_URL);
  await other.getByRole('button', { name: 'Sign out' }).click();
  await other.getByRole('heading', { name: 'Sign in' }).waitFor();
  check('a page about the visitor is gone after signing out', (await other.locator('.who').count()) === 0);
  await other.evaluate(() => {
    const look = () => ((window.seen ??= []).push(document.querySelector('.who')?.checkVisibility() ?? false), requestAnimationFrame(look));
    look();
  });
  await other.goBack();
  await other.waitForTimeout(1000);
  check('and does not come back with the back button', new URL(other.url()).pathname === '/sign-in' && !(await other.evaluate(() => window.seen?.includes(true))), other.url());
  await other.close();
  // The new task moved the last one to the next page, and it came back when that was removed.
  const real = problems.filter((problem) => !/flicker: "Weed bed 26"/.test(problem));
  problems.splice(0, problems.length, ...real);
  await button(/^Remove /).first().click();
  check('an action of someone who is signed out leads to signing in', await happens(page.waitForURL('**/sign-in')), page.url());
  // Chrome reports the refused call itself.
  problems.splice(0, problems.length, ...problems.filter((problem) => !/status of 401/.test(problem)));
  await signIn(page, 'sam');
  check('and then back to the page', await happens(page.waitForURL('**/teams/1?rows=60')), page.url());
  check('an editor changes only their own tasks', (await happens(button(/^Remove /).first().waitFor())) && (await button(/^Remove /).count()) === 1 && (await button('Invite').count()) === 0);
  check('no errors in the console', problems.length === 0, problems.join(' | '));
  await context.close();

  // The action has ended and the next page has come, but it takes a while to show it. Until then the form stays as it is.
  const slowed = await (await browser.newContext()).newPage();
  slowed.setDefaultTimeout(8000);
  const wrong = watch(slowed, 5000);
  await slowed.addInitScript(() => {
    // React tries again after a failure, and then tells of it only sometimes. It always makes an error with the cause.
    window.Error = new Proxy(Error, {
      apply(make, self, args) {
        if (args[1]?.cause) console.error(`React caught: ${args[1].cause}`);
        return Reflect.apply(make, self, args);
      },
    });
    const { read } = ReadableStreamDefaultReader.prototype;
    ReadableStreamDefaultReader.prototype.read = async function () {
      const row = await read.call(this);
      if (window.slowly) await new Promise((resolve) => setTimeout(resolve, 300));
      return row;
    };
  });
  await slowed.goto(`${BASE_URL}/teams/1`);
  await slowed.waitForFunction(isHydrated, 'form button');
  await slowed.evaluate(() => (window.slowly = true));
  await signIn(slowed, 'robin');
  check('a form whose action redirects waits for the next page', (await happens(slowed.locator('.people:visible').waitFor())) && wrong.length === 0, wrong.join(' | ').slice(0, 300));
  // The same, when the page is asked for because nobody is signed in any more.
  await slowed.context().clearCookies();
  await slowed.locator('main:visible').getByRole('button', { name: 'Add', exact: true }).click();
  await slowed.waitForURL('**/sign-in');
  await slowed.locator('main:visible').getByRole('heading', { name: 'Sign in' }).waitFor();
  await slowed.waitForTimeout(500);
  const others = wrong.filter((problem) => !/status of 4\d\d/.test(problem)); // Chrome reports the refused call itself.
  check('and so does one that leads to signing in', others.length === 0, others.join(' | ').slice(0, 300));
  await slowed.context().close();

  // The action has done its work, and the page that it leads to cannot be fetched. The browser can still load it.
  for (const [how, answer] of [['fails', (route) => route.fulfill({ status: 500, body: 'On fire' })], ['does not come', (route) => route.abort()]]) {
    const stuck = await (await browser.newContext()).newPage();
    stuck.setDefaultTimeout(8000);
    const thrown = [];
    stuck.on('pageerror', (error) => thrown.push(error.message));
    await stuck.goto(`${BASE_URL}/teams/1`);
    await stuck.waitForFunction(isHydrated, 'form button');
    await stuck.route('**/teams/1', (route) => (route.request().headers()['x-inertia'] ? answer(route) : route.continue()));
    await signIn(stuck, 'robin');
    const arrives = await happens(stuck.locator('.people:visible').waitFor());
    check(`when the next page ${how}, the browser loads it`, arrives && thrown.length === 0, `${stuck.url()} ${thrown.join(' | ').slice(0, 300)}`);
    await stuck.context().close();
  }

  // The connection breaks after the page has come, and before its slow parts.
  const broken = await (await browser.newContext({ viewport: { width: 900, height: 400 } })).newPage();
  broken.setDefaultTimeout(8000);
  await broken.goto(`${BASE_URL}/teams/1`);
  await signIn(broken, 'robin');
  await broken.locator('.people:visible').waitFor();
  let times = 0;
  await broken.route('**/teams/1?rows=40', async (route) => {
    if (!route.request().headers()['x-rsc-visit']) return slowly(route); // Only for the slow parts.
    times++;
    const response = await route.fetch();
    await route.fulfill({ response, body: `${(await response.text()).split('\n')[0]}\n` });
  });
  await broken.getByRole('link', { name: 'Show more tasks' }).scrollIntoViewIfNeeded();
  check('new rows are shown when a slow part does not come', await happens(broken.waitForFunction(() => document.querySelectorAll('.task').length === 40)), String(await broken.locator('.task').count()));
  check('without asking for the page twice', times === 1, String(times));
  await broken.context().close();

  // A new account, with a team of its own.
  const owner = await (await browser.newContext()).newPage();
  owner.setDefaultTimeout(8000);
  await owner.goto(`${BASE_URL}/sign-up`);
  for (const [label, value] of [['Name', 'Ada'], ['Email', 'ada@example.com'], ['Password', 'long enough'], ['Password again', 'long enough']]) await owner.getByLabel(label, { exact: true }).fill(value);
  await owner.getByRole('button', { name: 'Sign up' }).click();
  await owner.getByLabel('Name of the team').fill('Library');
  await owner.getByRole('button', { name: 'Start' }).click();
  await owner.getByRole('heading', { name: 'Library' }).waitFor();
  const invite = async (email) => {
    await owner.getByLabel('Invite someone by email').fill(email);
    await owner.getByRole('button', { name: 'Invite' }).click();
    return owner.getByRole('status').getByText(`An invitation is on its way to ${email}.`);
  };
  const said = await invite('kim@example.com');
  check('a message says what an action has done', await happens(said.waitFor()));
  await accessible(owner, 'a message about an action');
  check('and the invitation is on a list', await happens(owner.locator('.invited:visible', { hasText: 'kim@example.com' }).waitFor()));
  check('the message goes away by itself', await happens(said.waitFor({ state: 'detached', timeout: 15_000 })));

  // The link in the email leads to signing in, and from there back to the invitation.
  const kim = await (await browser.newContext()).newPage();
  kim.setDefaultTimeout(8000);
  await kim.goto(await linkFor('kim@example.com'));
  await signIn(kim, 'kim');
  const join = kim.locator('main:visible').getByRole('heading', { name: 'Join Library' });
  check('the link in an email leads to the invitation', await happens(join.waitFor()), kim.url());
  await accessible(kim, 'an invitation');
  check('and nobody is in the team before accepting', (await owner.locator('.people:visible', { hasText: 'Kim' }).count()) === 0);
  await kim.locator('main:visible').getByRole('button', { name: 'Accept' }).click();
  check('who accepts is in the team', await happens(kim.locator('.people:visible', { hasText: 'Kim' }).waitFor()), kim.url());
  check('which the owner sees at once', await happens(owner.locator('.people:visible', { hasText: 'Kim' }).waitFor()) && await happens(owner.locator('.invited:visible li').waitFor({ state: 'detached' })));
  await kim.context().close();

  // Without an account it is the same way.
  await (await invite('mia@example.com')).waitFor();
  const mia = await (await browser.newContext({ javaScriptEnabled: false })).newPage();
  mia.setDefaultTimeout(8000);
  await mia.goto(await linkFor('mia@example.com'));
  await mia.getByRole('link', { name: 'Sign up' }).click();
  for (const [label, value] of [['Name', 'Mia'], ['Email', 'mia@example.com'], ['Password', 'long enough'], ['Password again', 'long enough']]) await mia.getByLabel(label, { exact: true }).fill(value);
  await mia.getByRole('button', { name: 'Sign up' }).click();
  await mia.getByRole('button', { name: 'Accept' }).click();
  check('without JavaScript: a new person signs up and accepts', await happens(mia.getByRole('heading', { name: 'Library' }).waitFor()) && await mia.getByText('Mia').first().isVisible(), mia.url());
  await mia.context().close();
  await owner.context().close();

  const plain = await (await browser.newContext({ javaScriptEnabled: false })).newPage();
  plain.setDefaultTimeout(8000);
  await plain.goto(`${BASE_URL}/teams/1`);
  await signIn(plain, 'robin', 'wrong');
  check('without JavaScript: a wrong password is a message too', await happens(plain.getByText('These credentials do not match our records.').waitFor()));
  await signIn(plain, 'robin');
  check('without JavaScript: signing in leads back', await happens(plain.waitForURL('**/teams/1')), plain.url());
  await plain.getByRole('link', { name: 'Show more tasks' }).click();
  check('without JavaScript: a click shows more rows', await happens(plain.waitForURL('**/teams/1?rows=40')) && (await plain.locator('.task').count()) === 40, plain.url());
  await plain.getByLabel('Invite someone by email').fill('ada@example.com');
  await plain.getByRole('button', { name: 'Invite' }).click();
  check('without JavaScript: a message says what was done', await happens(plain.getByText('An invitation is on its way to ada@example.com.').waitFor()));
} finally {
  await browser.close();
}
finish();
