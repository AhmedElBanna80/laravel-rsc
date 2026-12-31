// The first page of the fresh app, in a real browser.
import { check, finish, happens, hydrated, launch, watch } from '../../examples/venues/e2e/support.mjs';

const browser = await launch();
try {
  const page = await browser.newPage();
  const problems = watch(page);
  await page.goto('http://localhost:8000/', { waitUntil: 'commit' });
  check('the fallback is there first', await happens(page.getByText('Loading reviews…').waitFor({ timeout: 900 })));
  await page.waitForFunction(hydrated('button'));
  // The slow part takes a second. The first time, starting the browser can take longer.
  let before = (await page.locator('.reviews').count()) === 0;
  for (let time = 1; !before && time < 5; time++) {
    await page.goto('http://localhost:8000/', { waitUntil: 'commit' });
    await page.waitForFunction(hydrated('button'));
    before = (await page.locator('.reviews').count()) === 0;
  }
  check('the page can be used before the slow part is there', before);
  await page.getByRole('button').click();
  check('a client component works', await happens(page.getByText('♥ Kasteel').waitFor({ timeout: 1000 })));
  check('the slow part follows', await happens(page.locator('.reviews').waitFor({ timeout: 3000 })));
  const html = await (await fetch('http://localhost:8000/')).text();
  check('and is in the HTML', html.includes('<p class="reviews">212 reviews</p>'));
  check('no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
} finally {
  await browser.close();
}
finish();
