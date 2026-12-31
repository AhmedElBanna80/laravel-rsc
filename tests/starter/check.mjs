// The page in a real browser. With the app's folder as argument it also changes the `.rsx` file.
import { readFileSync, writeFileSync } from 'node:fs';
import { check, finish, happens, hydrated, launch, saved, saveUntil, watch } from '../../examples/venues/e2e/support.mjs';

const [, , app] = process.argv;
console.log(app ? '\nIn development' : '\nIn production');
const browser = await launch();
try {
  const page = await browser.newPage();
  const problems = watch(page);
  const html = await (await fetch('http://localhost:8000/venue')).text();
  check('the page is in the HTML, with its slow part', html.includes('<h1>Kasteel</h1>') && html.includes('212 reviews'));

  await page.goto('http://localhost:8000/venue', { waitUntil: 'commit' });
  check('the fallback is there first', await happens(page.getByText('Loading reviews…').waitFor({ timeout: 900 })));
  await page.waitForFunction(hydrated('button'));
  await page.getByRole('button').click();
  check('a client component works', await happens(page.getByText('♥ Kasteel').waitFor({ timeout: 2000 })));
  check('the slow part follows', await happens(page.locator('.reviews').waitFor({ timeout: 3000 })));

  if (app) {
    const file = `${app}/resources/rsx/venue.rsx`;
    const changed = readFileSync(file, 'utf8').replace('212 reviews', '213 reviews');
    const times = await saveUntil(() => writeFileSync(file, changed), (timeout) => happens(page.getByText('213 reviews').waitFor({ timeout })));
    check('a change to the .rsx file is shown', times > 0, saved(times));
    check('and what was clicked stays', await page.getByText('♥ Kasteel').isVisible());
  }

  await page.goto('http://localhost:8000/');
  check("the starter's own page works", await happens(page.getByRole('main').or(page.locator('h1')).first().waitFor({ timeout: 3000 })));
  // Laravel's own script asks for the server until it is back.
  const ours = app ? problems.filter((problem) => !problem.includes('ERR_CONNECTION_REFUSED')) : problems;
  check('no errors or warnings', ours.length === 0, ours.join(' | ').slice(0, 400));
} finally {
  await browser.close();
}
finish();
