// Photos that open over the page, with an address of their own. Run with ../run.sh.
import { accessible, BASE_URL, check, finish, happens, hydrated, launch, watch } from '../../venues/e2e/support.mjs';

const browser = await launch();
try {
  const page = await browser.newPage();
  const problems = watch(page);
  const dialog = page.getByRole('dialog');
  const path = () => new URL(page.url()).pathname;
  const caption = (name) => page.locator('figcaption', { hasText: name });
  await page.goto(BASE_URL);
  await page.waitForFunction(hydrated('[aria-label=Note]'));
  await page.getByLabel('Note').fill('typed');
  const typed = async () => (await page.getByLabel('Note').inputValue()) === 'typed';

  // How long the address is there before the photo is.
  await page.evaluate(() => {
    let since;
    const look = (now) => {
      if (location.pathname === '/photos/1') since ??= now;
      if (document.querySelector('dialog')?.checkVisibility()) window.behind = [now - (since ?? now)];
      else requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await page.getByRole('link', { name: 'Dunes' }).click();
  check('a photo opens over the page', (await happens(dialog.getByRole('heading', { name: 'Dunes' }).waitFor({ timeout: 3000 }))) && (await caption('Fjord').count()) === 1);
  check('with an address of its own', path() === '/photos/1', path());
  const [behind] = await (await page.waitForFunction(() => window.behind?.map(Math.round))).jsonValue();
  check('and together with it', behind < 200, `${behind} ms later`);
  check('its slow part follows', await happens(dialog.locator('.exif').waitFor({ timeout: 3000 })));
  check('the page behind it stays as it was', await typed());

  await accessible(page, 'a photo over the page');
  await dialog.getByRole('button', { name: 'Like' }).click();
  check('an action refreshes both', (await happens(dialog.locator('.likes', { hasText: '1 likes' }).waitFor({ timeout: 4000 }))) && (await happens(caption('Dunes · 1 likes').waitFor({ timeout: 4000 }))), await caption('Dunes').textContent());
  check('and it stays open', (await dialog.count()) === 1 && path() === '/photos/1' && (await typed()));

  await dialog.getByRole('link', { name: 'Next photo' }).click();
  check('a link in it opens the next one there', (await happens(dialog.getByRole('heading', { name: 'Fjord' }).waitFor({ timeout: 3000 }))) && path() === '/photos/2' && (await typed()));
  await page.goBack();
  check('back: the one before', (await happens(dialog.getByRole('heading', { name: 'Dunes' }).waitFor({ timeout: 3000 }))) && path() === '/photos/1');
  check('with its slow part', await happens(dialog.locator('.exif', { hasText: '1/100' }).waitFor({ timeout: 4000 })));
  // After an action, Inertia brings the page of the history more than once, each time as a copy.
  const headings = [];
  for (let time = 0; time < 5; time++) {
    const likes = Number.parseInt(await dialog.locator('.likes').textContent(), 10);
    await dialog.getByRole('button', { name: 'Like' }).click();
    await dialog.locator('.likes', { hasText: `${likes + 1} likes` }).waitFor();
    await dialog.getByRole('link', { name: 'Next photo' }).click();
    await dialog.getByRole('heading', { name: 'Fjord' }).waitFor();
    await page.evaluate(() => {
      window.headings = [];
      window.watching = new MutationObserver(() => {
        const text = document.querySelector('dialog h2')?.textContent;
        if (text !== window.headings.at(-1)) window.headings.push(text);
      });
      window.watching.observe(document, { childList: true, subtree: true, characterData: true });
    });
    await page.waitForTimeout(time * 100); // Before, while and after its slow part comes.
    await page.goBack();
    await dialog.getByRole('heading', { name: 'Dunes' }).waitFor();
    await dialog.locator('.exif', { hasText: '1/100' }).waitFor();
    headings.push((await page.evaluate(() => (window.watching.disconnect(), window.headings))).join(' > '));
  }
  check('back: never the photo that was left again', headings.every((seen) => !/Dunes.*Fjord/.test(seen)), headings.join(', '));
  await dialog.getByRole('button', { name: 'Close' }).click();
  check('closing goes back to the page', (await happens(dialog.waitFor({ state: 'detached', timeout: 3000 }))) && path() === '/' && (await typed()), path());
  await page.goForward();
  check('forward opens it again', await happens(dialog.getByRole('heading', { name: 'Dunes' }).waitFor({ timeout: 3000 })));

  await page.reload();
  await page.waitForFunction(hydrated('a, button'));
  const own = (await happens(page.locator('.photo-page h1', { hasText: 'Dunes' }).waitFor())) && (await dialog.count()) === 0;
  // Once it was not, and nothing said what was there instead.
  check('loaded again, it is a page of its own', own, own ? '' : `${page.url()} ${await page.evaluate(() => document.body.innerText.slice(0, 200))}`);
  await page.getByRole('link', { name: 'All photos' }).click();
  await caption('Harbour').waitFor();

  await page.getByRole('link', { name: 'Harbour' }).click();
  await dialog.getByRole('heading', { name: 'Harbour' }).waitFor();
  await dialog.getByRole('button', { name: 'Delete' }).click();
  check('deleted: it closes, and the page has it no more', (await happens(dialog.waitFor({ state: 'detached', timeout: 4000 }))) && (await caption('Harbour').count()) === 0 && path() === '/', path());

  const others = problems.filter((problem) => !/status of 404/.test(problem));
  check('no errors or warnings', others.length === 0, others.join(' | ').slice(0, 600));

  // What cannot be read, such as the answer of an older server. Photos are fetched before they are clicked.
  const late = await browser.newPage();
  await late.route(/\/photos\/2\?_rsc=/, async (route) => {
    const answer = await route.fetch();
    await route.fulfill({ response: answer, body: (await answer.text()).replaceAll(/"\$rsc":\d+/g, '"$rsc":999') });
  });
  await late.goto(BASE_URL);
  await late.waitForFunction(hydrated('[aria-label=Note]'));
  await late.getByRole('link', { name: 'Dunes' }).click();
  await late.getByRole('dialog').getByRole('link', { name: 'Next photo' }).click();
  await late.waitForURL('**/photos/2');
  check('content that cannot be read does not leave the photo before it there', (await happens(late.getByRole('heading', { name: 'Dunes' }).waitFor({ state: 'detached', timeout: 3000 }))) && (await late.getByRole('heading', { name: 'Fjord' }).count()) === 0);
  await late.close();

  const key = process.platform === 'darwin' ? 'Meta' : 'Control'; // An old Playwright has no `ControlOrMeta`.
  await page.keyboard.down(key);
  const [tab] = await Promise.all([page.context().waitForEvent('page', { timeout: 3000 }).catch(() => null), page.getByRole('link', { name: 'Dunes' }).click()]);
  await page.keyboard.up(key);
  check('with a key held, the browser opens a tab', tab !== null && (await dialog.count()) === 0);
} finally {
  await browser.close();
}
finish();
