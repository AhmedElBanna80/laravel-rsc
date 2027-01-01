// The movie app in a real browser: search, ratings, reviews, and what is cached.
import { accessible, BASE_URL, check, finish, happens, hydrated, launch, watch } from '../../venues/e2e/support.mjs';

const browser = await launch();
try {
  const page = await browser.newPage();
  const problems = watch(page);
  // Pages that the visitor has left are still there, hidden.
  const main = page.locator('main:visible');
  const titles = () => main.locator('.card h2').allTextContents();
  const shows = (...wanted) =>
    happens(page.waitForFunction((wanted) => {
      const found = [...document.querySelectorAll('.card h2')].filter((title) => title.checkVisibility()).map((title) => title.textContent);
      return found.length === wanted.length && wanted.every((title, i) => found[i] === title);
    }, wanted, { timeout: 5000 }));
  const press = (name) => main.getByRole('button', { name });
  const pressed = (name, text) =>
    happens(main.locator('.rate[aria-pressed=true]', { hasText: name }).filter({ hasText: text }).waitFor({ timeout: 5000 }));

  await page.goto(BASE_URL);
  await page.waitForFunction(hydrated('.search input'));
  check('all movies are listed', (await titles()).length === 12);

  const search = main.getByRole('searchbox');
  await search.pressSequentially('matrix');
  check('search by title', await shows('The Matrix'));
  await search.fill('bathhouse');
  check('search by review text', await shows('Spirited Away'));
  await search.fill('');
  await main.getByRole('link', { name: 'Crime' }).click();
  check('movies of one genre', await shows('Heat', 'Knives Out'));
  await main.getByLabel('Sort by').selectOption('rating');
  check('the best rated first, in the same genre', await shows('Knives Out', 'Heat'));
  check('the address says so', new URL(page.url()).search === '?genre=Crime&sort=rating', page.url());
  // Links that Rust writes, from the struct that the page reads.
  for (const [genre, query] of [['All', '?sort=rating'], ['Crime', '?genre=Crime&sort=rating']]) {
    await main.getByRole('link', { name: genre, exact: true }).click();
    check(`the link to ${genre} keeps the order`, await happens(page.waitForURL((url) => url.search === query, { timeout: 5000 })), page.url());
  }
  check('with the best rated first, as the select says', (await shows('Knives Out', 'Heat')) && (await main.getByLabel('Sort by').inputValue()) === 'rating');

  // Two visitors, so that what is seen comes from the shared cache.
  const other = await (await browser.newContext()).newPage();
  const loved = async () => (await other.locator('.most-loved li a').allTextContents()).join(', ');
  await other.goto(BASE_URL);
  const before = await loved();

  await main.getByRole('link', { name: 'Heat' }).click();
  await main.getByRole('heading', { name: 'Heat', level: 1 }).waitFor();
  check('similar movies come from a promise', await happens(main.locator('.similar a', { hasText: 'Knives Out (2019)' }).waitFor({ timeout: 5000 })));
  await press(/very much/).click();
  check('like very much shows at once', await pressed('Like very much', '1'));
  await press(/👍/).click();
  check('one visitor has one rating', (await pressed('👍 Like', '1')) && (await press(/very much/).textContent()).endsWith('0'));
  await press(/👍/).click();
  check('pressing it again takes it back', await happens(page.waitForFunction(() => ![...document.querySelectorAll('.rate[aria-pressed=true]')].some((button) => button.checkVisibility()), null, { timeout: 5000 })));
  await press(/very much/).click();
  await pressed('Like very much', '1');

  await other.goto(`${BASE_URL}/?genre=Crime`);
  check('update_tag: another visitor sees the new number in a cached list', (await other.locator('.card', { hasText: 'Heat' }).textContent()).includes('❤️ 1'));
  const stale = await loved();
  check('revalidate_tag: the old "most loved" is shown once more', stale === before && !stale.includes('Heat'), stale);
  let fresh = stale;
  for (let i = 0; i < 20 && !fresh.includes('Heat'); i++) {
    await other.waitForTimeout(100);
    await other.reload();
    fresh = await loved();
  }
  check('and then the new one', fresh.includes('Heat'), fresh);
  await other.goto(page.url());
  check("a visitor's own rating is not shown to another", (await other.locator('.rate[aria-pressed=true]').count()) === 0);

  await press('Add review').click();
  check('an empty review gets messages', await happens(main.locator('.error').nth(1).waitFor({ timeout: 5000 })));
  await accessible(page, 'a movie, and a form with messages');
  await main.getByLabel('Your name').fill('Jo');
  await main.getByLabel('Review', { exact: true }).fill('Two people drink coffee & <b>nobody</b> blinks.');
  await press('Add review').click();
  const added = main.locator('.reviews li', { hasText: '<b>nobody</b> blinks' });
  check('a new review shows at once', await happens(added.waitFor({ timeout: 5000 })));

  const plain = await (await browser.newContext({ javaScriptEnabled: false })).newPage();
  await plain.goto(page.url());
  check('without JavaScript the reviews are there', await happens(plain.getByText('blinks').waitFor({ timeout: 3000 })));
  await plain.getByRole('button', { name: /👍/ }).click();
  check('and rating works', await happens(plain.locator('.rate[aria-pressed=true]', { hasText: '👍 Like 1' }).waitFor({ timeout: 5000 })));

  // Development mode advises this for a small query that a busy computer took a moment longer for.
  const wrong = problems.filter((problem) => !/could show nothing for 1?\d\d ms, until this was ready: `pages::Rate`\./.test(problem));
  check('no errors or warnings', wrong.length === 0, wrong.join(' | ').slice(0, 500));
  if (process.env.SHOTS) {
    await page.screenshot({ path: `${process.env.SHOTS}/movie.png`, fullPage: true });
    await page.goto(`${BASE_URL}/?sort=rating`);
    await page.screenshot({ path: `${process.env.SHOTS}/movies.png` });
  }
} finally {
  await browser.close();
}
finish();
