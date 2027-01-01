// Two people look at the same team: what one changes appears for the other.
import { accessible, BASE_URL, check, finish, happens, info, isOldest, launch, watch } from '../../venues/e2e/support.mjs';

const browser = await launch();
const problems = [];
const listening = async (page) => { for (let i = 0; i < 80 && !page.listens; i++) await page.waitForTimeout(100); };
/** Firefox says that a page could not subscribe when it is left before that has ended. */
const goTo = async (page, path) => {
  await listening(page);
  page.listens = false;
  await page.goto(BASE_URL + path);
};
const visitor = async (name) => {
  const page = await (await browser.newContext({ viewport: { width: 900, height: 700 } })).newPage();
  page.setDefaultTimeout(8000);
  const own = watch(page, 5000);
  problems.push(own);
  page.problems = own;
  page.told = [];
  // The socket goes through here, so that it can be cut: a browser that is offline may keep the one it has.
  let open;
  let isCut = false;
  const hears = (message) => {
    page.told.push(String(message));
    if (String(message).includes('subscription_succeeded')) page.listens = true;
  };
  // In so old a browser the tool can only look on.
  if (isOldest) page.on('websocket', (socket) => socket.on('framereceived', ({ payload }) => hears(payload)));
  else await page.routeWebSocket(/\/app\//, (socket) => {
    if (isCut) return socket.close();
    open = socket;
    const server = socket.connectToServer();
    socket.onMessage((message) => server.send(message));
    server.onMessage((message) => {
      hears(message);
      socket.send(message);
    });
  });
  page.cut = async (cut) => {
    isCut = cut;
    if (cut) await open.close();
  };
  await page.goto(`${BASE_URL}/teams/1`);
  await page.getByLabel('Email').fill(`${name}@example.com`);
  await page.getByLabel('Password').fill('password');
  await page.getByRole('button', { name: 'Sign in' }).click();
  await page.locator('.people:visible').waitFor();
  await listening(page);
  return page;
};
// What is below the list gets a key, not a click: scrolling there makes the list longer, and moves it away from the mouse.
const task = (page, text) => page.locator('main:visible .task', { hasText: text });
const add = async (page, title) => {
  await page.locator('main:visible').getByLabel('New task').fill(title);
  await page.locator('main:visible').getByRole('button', { name: 'Add', exact: true }).click();
  await task(page, title).waitFor();
};
try {
  const [robin, sam] = await Promise.all([visitor('robin'), visitor('sam')]);
  check('both listen to their team', robin.listens === true && sam.listens === true);

  let documents = 0;
  sam.on('request', (request) => request.resourceType() === 'document' && documents++);
  const loads = [];
  robin.on('request', (request) => request.headers()['x-inertia'] && loads.push(request.url()));
  await sam.locator('main:visible').getByLabel('New task').fill('Not finished yet');
  await add(robin, 'Paint the shed');
  check('a task that one person adds appears for the other', await happens(task(sam, 'Paint the shed').waitFor()));
  check('without a reload', documents === 0, String(documents));
  check('and what the other one typed stays', (await sam.locator('main:visible').getByLabel('New task').inputValue()) === 'Not finished yet');
  await robin.waitForTimeout(1500); // Inertia waits up to a second between two refreshes.
  check('the one who added it does not fetch the page again', loads.length === 0, loads.join());
  check('what is sent to everyone who listens does not have the task', sam.told.some((text) => text.includes('TeamChanged')) && !sam.told.some((text) => text.includes('Paint the shed')));

  // What Robin's page asks for because of Sam is answered late, after Robin has done something too.
  const slowly = async (route) => {
    if (!route.request().headers()['x-inertia-partial-component']) return route.continue();
    const response = await route.fetch();
    late++;
    await new Promise((resolve) => setTimeout(resolve, 1500));
    await route.fulfill({ response }).catch(() => {});
  };
  let late = 0;
  const askedFor = async (count) => { for (let i = 0; i < 80 && late < count; i++) await robin.waitForTimeout(100); };
  const buttons = robin.locator('main:visible');
  await robin.route('**/teams/1*', slowly);
  await add(sam, 'Rake the leaves');
  await askedFor(1);
  await buttons.getByRole('button', { name: 'Finish Paint the shed' }).click();
  await buttons.getByRole('button', { name: 'Open Paint the shed' }).waitFor();
  check('and that shows both in the end', await happens(task(robin, 'Rake the leaves').waitFor()));
  await robin.waitForTimeout(2000);
  check('an older answer does not undo what one has done oneself', await buttons.getByRole('button', { name: 'Open Paint the shed' }).isVisible());
  const before40 = late;
  await add(sam, 'Sharpen the tools');
  await askedFor(before40 + 1);
  await buttons.getByRole('link', { name: 'Show more tasks' }).scrollIntoViewIfNeeded();
  await robin.waitForFunction(() => document.querySelectorAll('.task').length >= 40);
  await robin.waitForTimeout(3500);
  check('nor does it make a long list short again', (await buttons.locator('.task').count()) >= 40 && (await task(robin, 'Sharpen the tools').count()) === 1, String(await buttons.locator('.task').count()));
  await robin.unroute('**/teams/1*', slowly);

  // A message stays when someone else changes the page.
  await goTo(robin, '/teams/1'); // With the first rows only.
  await listening(robin);
  const status = robin.getByRole('status').getByText('An invitation is on its way to lee@example.com.');
  await robin.locator('main:visible').getByLabel('Invite someone by email').fill('lee@example.com');
  // The visitor asks for more rows after the action was sent and before its answer. That changes the address.
  const rows = (url) => new URL(url).searchParams.get('rows');
  let ask;
  const asked = new Promise((resolve) => (ask = resolve));
  let from;
  await robin.route('**/teams/1?rows=*', async (route) => {
    if (route.request().method() === 'GET') await asked;
    await route.fallback();
  });
  await robin.route('**/teams/1*invite*', async (route) => {
    from = rows(route.request().url());
    const response = await route.fetch();
    ask();
    for (let i = 0; i < 80 && rows(robin.url()) === from; i++) await robin.waitForTimeout(100);
    await route.fulfill({ response });
  });
  await robin.locator('main:visible').getByRole('button', { name: 'Invite' }).press('Enter');
  await Promise.race([asked, robin.waitForTimeout(8000)]);
  await buttons.getByRole('link', { name: 'Show more tasks' }).click();
  const isSaid = await happens(status.waitFor());
  check('what an action says is shown, also when the list has grown meanwhile', isSaid && rows(robin.url()) !== from, `${from} ${rows(robin.url())}`);
  await add(sam, 'Order compost');
  await task(robin, 'Order compost').waitFor();
  check('what an action has said stays when someone else changes the page', await status.isVisible());

  if (isOldest) {
    info('not tested in an old browser', 'a lost connection: Playwright cannot cut one there');
    await add(robin, 'A task to look at');
    await robin.waitForTimeout(5000); // It is removed below. Sooner than this it would count as flicker.
  } else {
    await sam.cut(true);
    const before = sam.told.length;
    await add(robin, 'A task to look at');
    await add(robin, 'Mow the lawn');
    await sam.waitForTimeout(1500);
    check('without a connection it hears nothing', sam.told.length === before && (await task(sam, 'Mow the lawn').count()) === 0);
    await sam.cut(false);
    check('after a lost connection the page is up to date', await happens(task(sam, 'Mow the lawn').waitFor({ timeout: 30_000 })));
  }

  // What is open in a `<Slot>` follows changes too.
  const panel = sam.getByRole('complementary', { name: 'Task' });
  await sam.locator('main:visible').getByRole('link', { name: 'A task to look at' }).waitFor();
  await sam.locator('main:visible').getByRole('link', { name: 'A task to look at' }).click();
  check('a task opens over the page', (await happens(panel.getByText('Open', { exact: true }).waitFor())) && /\/tasks\/\d+$/.test(sam.url()), sam.url());
  await accessible(sam, 'a task over the page');
  const own = await sam.context().newPage();
  await own.goto(sam.url());
  await own.getByRole('heading', { name: 'A task to look at', level: 1 }).waitFor();
  await accessible(own, 'a task on a page of its own');
  await own.close();
  await sam.evaluate(() => (document.querySelector('.panel').here = true));
  const robins = robin.locator('main:visible');
  await sam.route('**/tasks/*', (route) => route.abort());
  await robins.getByRole('button', { name: 'Finish A task to look at' }).click();
  await sam.locator('.task.done:visible', { hasText: 'A task to look at' }).waitFor();
  check('without an answer it stays as it is', await happens(panel.getByText('Open', { exact: true }).waitFor()));
  await sam.unroute('**/tasks/*');
  await robins.getByRole('button', { name: 'Open A task to look at' }).click();
  await sam.locator('.task:not(.done):visible', { hasText: 'A task to look at' }).waitFor();
  await robins.getByRole('button', { name: 'Finish A task to look at' }).click();
  check('it follows what someone else changes', await happens(panel.getByText('Done', { exact: true }).waitFor()));
  check('next to the page behind it', await happens(sam.locator('.task.done:visible', { hasText: 'A task to look at' }).waitFor()));
  check('and stays the same element, at its address', (await sam.evaluate(() => document.querySelector('.panel').here === true)) && /\/tasks\/\d+$/.test(sam.url()), sam.url());
  await robins.getByRole('button', { name: 'Remove A task to look at' }).click();
  check('it closes when someone else has removed it', (await happens(panel.waitFor({ state: 'detached' }))) && (await happens(sam.waitForURL(/\/teams\/1/))), sam.url());
  check('and the page behind it is left', await happens(task(sam, 'A task to look at').waitFor({ state: 'detached' })) && (await sam.locator('.task:visible').count()) > 0);
  await add(robin, 'After that');
  check('which still follows changes', await happens(task(sam, 'After that').waitFor()));
  const already = sam.problems.length;
  await sam.goBack();
  await sam.waitForTimeout(500);
  // The browser's history has the page from before "After that", which shows until the new one is there. When the page that
  // is left is drawn once more first, that counts as a flicker.
  const older = /flicker: ("After that" was gone|"(?!After that)[^"]*" jumped)/;
  sam.problems.push(...sam.problems.splice(already).filter((problem) => !older.test(problem)));
  check('and going back does not show it again', (await panel.count()) === 0, sam.url());
  await goTo(sam, '/teams/1');
  await listening(sam);

  await robin.locator('main:visible').getByRole('button', { name: 'Remove Sam' }).press('Enter');
  await robin.locator('.people:visible', { hasText: 'Sam' }).waitFor({ state: 'detached' });
  await add(robin, 'A secret');
  await sam.waitForTimeout(2500);
  check('someone who has left the team gets nothing', (await task(sam, 'A secret').count()) === 0);
  check('and is told so', await happens(sam.getByRole('heading', { name: 'Your teams' }).waitFor()), sam.url());
  // 409 is how Inertia is told to go to another address. A request of the task that was open is cut off above, and later its task is gone.
  const found = problems.flat().filter((problem) => !/status of 409|(status of 404|ERR_FAILED).*\/tasks\/\d+|WebSocket|connection to the server at wss?:/.test(problem));
  check('no errors in the console', found.length === 0, found.join(' | ').slice(0, 900));

  // After the check above, which counts every change of the same text as a flicker.
  await add(robin, 'A task to look at');
  // The browser's history has the page as it was before. Someone who only looks: an action has a refresh of its own.
  const kim = await visitor('kim');
  const kims = kim.locator('main:visible');
  const looksAt = kims.getByRole('link', { name: 'A task to look at' });
  const done = kim.locator('.task.done:visible', { hasText: 'A task to look at' });
  await looksAt.click();
  await kim.locator('.panel').getByText('Open', { exact: true }).waitFor();
  await robins.getByRole('button', { name: 'Finish A task to look at' }).click();
  await kim.locator('.panel').getByText('Done', { exact: true }).waitFor();
  await done.waitFor();
  await kim.goBack();
  await kim.locator('.panel').waitFor({ state: 'detached' });
  check('the back button closes it, and the page has the change', await happens(done.waitFor()));
  await kim.locator('.bar:visible').getByRole('link', { name: 'Teams' }).click();
  await kim.getByRole('heading', { name: 'Your teams' }).waitFor();
  await robins.getByRole('button', { name: 'Open A task to look at' }).click();
  await robins.getByRole('button', { name: 'Finish A task to look at' }).waitFor();
  kim.listens = false;
  await kim.goBack();
  check('a page that follows changes has them after coming back to it', (await happens(done.waitFor({ state: 'detached' }))) && (await happens(looksAt.waitFor())));
  // The page of the task alone has no slow parts, which would be asked for anyway.
  await goTo(kim, await looksAt.getAttribute('href'));
  await kims.getByText('Open', { exact: true }).waitFor();
  await kim.locator('.bar:visible').getByRole('link', { name: 'Teams' }).click();
  await kim.getByRole('heading', { name: 'Your teams' }).waitFor();
  await robins.getByRole('button', { name: 'Finish A task to look at' }).click();
  await robins.getByRole('button', { name: 'Open A task to look at' }).waitFor();
  kim.listens = false;
  await kim.goBack();
  check('also a page without slow parts', await happens(kims.getByText('Done', { exact: true }).waitFor()));
  await goTo(kim, '/teams/1');
  await listening(kim);

  // Something is opened while the page has a change on its way.
  let held = 0;
  await kim.route('**/teams/1*', async (route) => {
    if (route.request().headers()['x-inertia-partial-data'] && held++ === 0) await new Promise((resolve) => setTimeout(resolve, 3000));
    await route.continue().catch(() => {});
  });
  await add(robin, 'On its way');
  for (let i = 0; i < 80 && held === 0; i++) await kim.waitForTimeout(50);
  await looksAt.click();
  await kim.locator('.panel').waitFor();
  check('what is opened does not hold up a change of the page', held > 0 && (await happens(task(kim, 'On its way').waitFor())), String(held));
  await kim.unrouteAll({ behavior: 'ignoreErrors' });
  await robins.getByRole('button', { name: 'Remove Kim' }).press('Enter');
  await add(robin, 'Another secret');
  check('someone who has left the team does not keep a task open either', (await happens(kim.getByRole('heading', { name: 'Your teams' }).waitFor())) && (await kim.locator('.panel').count()) === 0, kim.url());
  // Its task was removed, and Kim too. The same text comes and goes, which counts as a flicker.
  const wrong = problems.at(-1).filter((problem) => !/flicker|status of 409|status of 404.*\/tasks\/\d+|WebSocket/.test(problem));
  check('no errors in the console meanwhile', wrong.length === 0, wrong.join(' | ').slice(0, 900));
  await kim.context().close();

  // The visitor leaves while the page is asked for again: the next page has the message, once.
  // After the check above: someone who is removed and added again looks like a flicker, on every page of the team.
  const tab = await robin.context().newPage();
  tab.setDefaultTimeout(8000);
  const team = tab.locator('main:visible');
  const message = tab.getByRole('status').getByText('An invitation is on its way to lee@example.com.');
  for (const [how, leave] of [
    ['with a link', () => tab.locator('.bar:visible').getByRole('link', { name: 'Teams' }).click()],
    ['with the back button', () => tab.goBack()],
  ]) {
    await tab.unrouteAll({ behavior: 'ignoreErrors' });
    await tab.goto(`${BASE_URL}/`);
    await tab.locator('.teams:visible a').first().click();
    await team.getByLabel('Invite someone by email').waitFor();
    await tab.waitForTimeout(300);
    await team.getByRole('button', { name: 'Withdraw lee@example.com' }).press('Enter');
    await team.getByRole('button', { name: 'Withdraw lee@example.com' }).waitFor({ state: 'detached' });
    await tab.evaluate(() => {
      window.saidTimes = 0;
      document.addEventListener('inertia:flash', () => window.saidTimes++);
    });
    let isAnswered = false;
    let isAskedAgain = false;
    await tab.route('**/teams/1**', async (route) => {
      const request = route.request();
      if (request.method() === 'GET' && isAnswered && !request.headers()['x-rsc-shell']) {
        isAskedAgain = true;
        await new Promise((resolve) => setTimeout(resolve, 3000));
      }
      if (!request.url().includes('invite')) return route.continue().catch(() => {});
      const response = await route.fetch();
      // As when the list grows.
      await tab.evaluate(() => history.replaceState(history.state, '', '/teams/1?rows=39'));
      isAnswered = true;
      await route.fulfill({ response });
    });
    await team.getByLabel('Invite someone by email').fill('lee@example.com');
    await team.getByRole('button', { name: 'Invite' }).press('Enter');
    for (let i = 0; i < 80 && !isAskedAgain; i++) await tab.waitForTimeout(50);
    await leave();
    await tab.waitForURL(`${BASE_URL}/`);
    const isShown = await happens(message.waitFor());
    await tab.waitForTimeout(1000);
    const times = await tab.evaluate(() => window.saidTimes);
    check(`and on the next page of a visitor who leaves ${how}, once`, isAskedAgain && isShown && (await message.isVisible()) && times === 1, `${isAskedAgain} ${isShown} ${times}`);
  }
  await tab.unrouteAll({ behavior: 'ignoreErrors' });
  await tab.close();
} finally {
  await browser.close();
}
finish();
