// What the page does with content it cannot show, and with ordinary props that
// look a little like server content. Rust's answer is altered on its way to the
// browser. Run with ../run.sh.
import { alterVisits, BASE_URL, check, finish, launch, watch, hydrated } from './support.mjs';

const browser = await launch();

async function visitWith(alter) {
  const page = await browser.newPage();
  const errors = watch(page);
  await page.goto(BASE_URL);
  // What is typed before React has started is not a search.
  await page.waitForFunction(hydrated('input[name=q]'));
  await page.getByRole('button', { name: 'Add Kasteel Ter Hooie to favorites' }).click();
  await page.locator('.layout-counter').click();
  await alterVisits(page, /\?q=gent$/, ([first, ...rows]) => {
    const json = JSON.parse(first);
    alter(json.props);
    return [JSON.stringify(json), ...rows];
  });
  await page.locator('input[name=q]').fill('gent');
  await page.waitForURL(/\?q=gent$/);
  await page.waitForTimeout(500);
  return { page, errors };
}

try {
  for (const [name, alter, message] of [
    ['a corrupted description', (props) => Object.assign(props.content, { flight: '0:["$","main', open: undefined }), ''],
    ['another format version', (props) => (props.content.$rsc = 99), 'format 99'],
  ]) {
    const { page, errors } = await visitWith(alter);
    check(`${name}: the rest of the page stays`, (await page.locator('.layout-counter').textContent().catch(() => '')) === 'Layout clicks: 1');
    check(`${name}: the content is taken away and the error is logged`, (await page.locator('main').count()) === 0 && errors.some((e) => e.includes(message)), errors.join(' | ').slice(0, 300));
    await page.unrouteAll();
    await page.getByRole('link', { name: 'All venues' }).click();
    check(`${name}: going to working content shows it again`, await page.locator('.card').first().waitFor({ timeout: 3000 }).then(() => true, () => false));
    await page.close();
  }
  const { page, errors } = await visitWith((props) => (props.trip = { flight: 'KL 1234' }));
  check('an ordinary prop with a `flight` field is left alone', (await page.locator('.card').count()) === 1 && errors.length === 0, errors.join(' | '));
} finally {
  await browser.close();
}
finish();
