// What the page does with content it cannot show, and with ordinary props that
// look a little like server content. Rust's answer is altered on its way to the
// browser. Run with ../run.sh.
import { existsSync, readdirSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { chromium } from 'playwright-core';

const BASE_URL = process.env.BASE_URL ?? 'http://localhost:8000';
const cache = join(homedir(), 'Library/Caches/ms-playwright');
const build = existsSync(cache) ? readdirSync(cache).filter((d) => /^chromium-\d+$/.test(d)).sort().pop() : undefined;
const executablePath = process.env.CHROME_PATH ?? (build && join(cache, build, 'chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing'));
const browser = await chromium.launch(executablePath ? { executablePath } : { channel: 'chrome' });

let failed = 0;
let total = 0;
const check = (name, pass, detail = '') => {
  total++;
  if (!pass) failed++;
  console.log(`${pass ? 'PASS' : 'FAIL'}  ${name}${pass || !detail ? '' : `  (${detail})`}`);
};

async function visitWith(alter) {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.goto(BASE_URL);
  await page.getByRole('button', { name: 'Add Kasteel Ter Hooie to favorites' }).click();
  await page.locator('.layout-counter').click();
  await page.route(/\?q=gent$/, async (route) => {
    const response = await route.fetch();
    const json = await response.json();
    alter(json.props);
    await route.fulfill({ response, json });
  });
  await page.locator('input[name=q]').fill('gent');
  await page.waitForURL(/\?q=gent$/);
  await page.waitForTimeout(500);
  return { page, errors };
}

try {
  for (const [name, alter, message] of [
    ['a corrupted description', (props) => (props.content.flight = '0:["$","main'), ''],
    ['another format version', (props) => (props.content.$rsc = 2), 'format 2'],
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
console.log(`\n${total - failed} of ${total} checks passed`);
process.exit(failed ? 1 : 0);
