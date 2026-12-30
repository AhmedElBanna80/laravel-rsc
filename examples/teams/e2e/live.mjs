// Two people look at the same team: what one changes appears for the other.
import { BASE_URL, check, finish, happens, launch, watch } from '../../venues/e2e/support.mjs';

const browser = await launch();
const problems = [];
const visitor = async (name) => {
  const page = await (await browser.newContext({ viewport: { width: 900, height: 700 } })).newPage();
  page.setDefaultTimeout(8000);
  const own = watch(page, 5000);
  problems.push(own);
  page.told = [];
  // The socket goes through here, so that it can be cut: a browser that is offline may keep the one it has.
  let open;
  let isCut = false;
  await page.routeWebSocket(/:8085/, (socket) => {
    if (isCut) return socket.close();
    open = socket;
    const server = socket.connectToServer();
    socket.onMessage((message) => server.send(message));
    server.onMessage((message) => {
      page.told.push(String(message));
      if (String(message).includes('subscription_succeeded')) page.listens = true;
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
  for (let i = 0; i < 80 && !page.listens; i++) await page.waitForTimeout(100);
  return page;
};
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

  await sam.cut(true);
  const before = sam.told.length;
  await add(robin, 'Mow the lawn');
  await sam.waitForTimeout(1500);
  check('without a connection it hears nothing', sam.told.length === before && (await task(sam, 'Mow the lawn').count()) === 0);
  await sam.cut(false);
  check('after a lost connection the page is up to date', await happens(task(sam, 'Mow the lawn').waitFor({ timeout: 30_000 })));

  await robin.locator('main:visible').getByRole('button', { name: 'Remove Sam' }).click();
  await robin.locator('.people:visible', { hasText: 'Sam' }).waitFor({ state: 'detached' });
  await add(robin, 'A secret');
  await sam.waitForTimeout(2500);
  check('someone who has left the team gets nothing', (await task(sam, 'A secret').count()) === 0 && !sam.told.some((text) => text.includes('A secret')));
  check('and is told so', await happens(sam.getByRole('heading', { name: 'Your teams' }).waitFor()), sam.url());
  const found = problems.flat().filter((problem) => !/status of 40[34]|WebSocket|connection to the server at wss?:/.test(problem));
  check('no errors in the console', found.length === 0, found.join(' | ').slice(0, 900));
} finally {
  await browser.close();
}
finish();
