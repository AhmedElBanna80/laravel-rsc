// Visits pages before the checks of the development mode, so that Vite has compiled their files. Run by ../run.sh.
import { BASE_URL, launch } from './support.mjs';

const browser = await launch();
try {
  const page = await browser.newPage();
  for (const path of ['/', '/links', '/guest-book', '/deferred-content', `/failures?until=${Date.now()}`]) {
    // Vite may load the page again when it finds another package. Lazily loaded components are there when the network is idle.
    await page.goto(BASE_URL + path, { waitUntil: 'networkidle' });
    await page.waitForFunction(() => Object.keys(document.getElementById('app')).some((key) => key.startsWith('__reactContainer')), null, { timeout: 60_000 });
  }
} finally {
  await browser.close();
}
