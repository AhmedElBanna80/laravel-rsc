// A promise as a prop of a client component, as in Next.js. Run with ../run.sh.
import { BASE_URL, check, finish, happens, hydrated, launch, seesInNext, watch } from './support.mjs';

const browser = await launch();
const URL_ = `${BASE_URL}/forecast?city=Ghent`;
try {
  await (await fetch(URL_)).text(); // Warm up.
  // A busy computer can hold up the first part for as long as the promise takes, and then both come at once. So it asks up to five
  // times. A page that waits for the promise never has the two apart.
  let html, first, value, apart, isFirst;
  let asked = 0;
  while (asked < 5 && !(apart && isFirst)) {
    asked += 1;
    const started = performance.now();
    const response = await fetch(URL_);
    const text = new TextDecoder();
    html = '';
    first = value = undefined;
    for await (const chunk of response.body) {
      const before = html;
      html += text.decode(chunk, { stream: true });
      if (html.includes('Reading the forecast…')) first ??= performance.now() - started;
      if (value !== undefined || !html.includes('Friday')) continue;
      value = performance.now() - started;
      isFirst = before.includes('Reading the forecast…');
    }
    apart = value - first > 400;
  }
  check('the page does not wait for the promise', apart, `${Math.round(first)} and ${Math.round(value)} ms${asked > 1 ? `, asked ${asked} times` : ''}`);
  check("the app's own fallback is shown, not an empty place", isFirst);
  check('the value follows, also as HTML', html.includes('<span>Friday: 18 °C</span>'));

  const crawler = await (await fetch(URL_, { headers: { 'User-Agent': 'Googlebot' } })).text();
  const shown = crawler.slice(crawler.indexOf('<main')); // The page's JSON has the fallback too.
  check('a crawler gets the value in its place', shown.includes('<span>Friday: 18 °C</span>') && !shown.includes('Reading the forecast…'));

  const page = await browser.newPage();
  page.setDefaultTimeout(8000);
  const problems = watch(page);
  const days = page.locator('.forecast span');
  const shows = (wanted) => happens(page.waitForFunction((wanted) => document.querySelector('.forecast span')?.textContent === wanted, wanted));
  const reading = await seesInNext(page, '.reading');
  await page.goto(URL_, { waitUntil: 'commit' });
  check('the fallback is seen', await reading());
  check('then the value', await shows('Friday: 18 °C'));
  check('a server component that reads the same is shown too', (await page.locator('.warmest').textContent()) === 'At most 21 °C');
  await page.waitForFunction(hydrated('.forecast button'));
  await page.getByRole('button', { name: 'Next day' }).click();
  check('the component works', await shows('Saturday: 21 °C'));
  await page.getByRole('button', { name: 'Refresh' }).click();
  await page.waitForTimeout(1200);
  check('a refresh keeps its state', (await days.textContent()) === 'Saturday: 21 °C');
  await page.getByRole('link', { name: 'Bruges' }).click();
  check('after a navigation the new value comes too', await shows('Friday: 15 °C'));
  check('no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));

  await page.goto(`${BASE_URL}/forecast?city=Atlantis`);
  check('a promise that fails shows the error fallback, with an id', await happens(page.getByText(/^No forecast\. Code \w+\.$/).waitFor()));
} finally {
  await browser.close();
}
finish();
