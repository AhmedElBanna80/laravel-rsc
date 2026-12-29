// Does the watcher of steady.mjs see what flickers, and only that?
import { check, finish, launch, watch } from './support.mjs';

const CASES = {
  'a text that blinks is noticed': ['text.hidden = true; setTimeout(() => (text.hidden = false), 60)', /"Hello there" was gone/],
  'a text that jumps away and back is noticed': ["text.style.marginTop = '50px'; setTimeout(() => (text.style.marginTop = ''), 60)", /"Hello there" jumped/],
  'a title that blinks is noticed': ["document.title = ''; setTimeout(() => (document.title = 'Films'), 5)", /title "Films" was gone/],
  'a fallback may go, and what is under it may move': ["fallback.remove(); text.style.marginTop = '50px'"],
  'two things that change may bring it back to its place': ["fallback.remove(); setTimeout(() => (text.insertAdjacentHTML('beforebegin', '<p>A map of it</p>')), 60)"],
  'what is hidden for longer was on purpose': ['text.hidden = true; setTimeout(() => (text.hidden = false), 600)'],
  'a button may say something else meanwhile': ["button.textContent = 'Saving…'; setTimeout(() => (button.textContent = 'Save it'), 60)"],
};
const browser = await launch();
try {
  await Promise.all(
    Object.entries(CASES).map(async ([name, [change, expected]]) => {
      const page = await browser.newPage();
      const problems = watch(page);
      const body = `<!DOCTYPE html><html><head><meta charset="utf-8"><title>Films</title></head><body><p id="fallback">Loading it</p><p id="text">Hello there</p><button id="button">Save it</button>
        <script>const [fallback, text, button] = ['fallback', 'text', 'button'].map((id) => document.getElementById(id)); setTimeout(() => { ${change} }, 200)</script></body></html>`;
      await page.route('**/*', (route) => route.fulfill({ contentType: 'text/html', body }));
      await page.goto('http://flicker.test/');
      await page.waitForTimeout(1000);
      check(name, expected ? problems.length === 1 && expected.test(problems[0]) : problems.length === 0, problems.join(' | '));
    }),
  );
} finally {
  await browser.close();
}
finish();
