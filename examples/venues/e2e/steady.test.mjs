// Does the watcher of steady.mjs see what flickers, and only that?
import { check, finish, launch, watch } from './support.mjs';

// Long: when the computer is busy, a browser draws only a few times a second.
const MOMENT = 2000;

const CASES = {
  'a text that blinks is noticed': ['text.hidden = true; soon(() => (text.hidden = false))', /"Hello there" was gone/],
  'a text that jumps away and back is noticed': ["text.style.marginTop = '50px'; soon(() => (text.style.marginTop = ''))", /"Hello there" jumped/],
  'also when it comes back in two steps': ["text.style.marginTop = '50px'; soon(() => ((text.style.marginTop = '90px'), soon(() => (text.style.marginTop = ''))))", /"Hello there" jumped/],
  'a title that is another one for a moment is noticed': ["document.title = 'Loading'; setTimeout(() => (document.title = 'Films'), 20)", /title "Films" was gone/],
  'a title that blinks is noticed': ["document.title = ''; setTimeout(() => (document.title = 'Films'), 5)", /title "Films" was gone/],
  'a fallback may go, and what is under it may move': ["fallback.remove(); text.style.marginTop = '50px'"],
  'two things that change may bring it back to its place': ["fallback.remove(); soon(() => (text.insertAdjacentHTML('beforebegin', '<p>A map of it</p>')))"],
  'what is hidden for longer was on purpose': [`text.hidden = true; setTimeout(() => (text.hidden = false), ${MOMENT * 1.5})`],
  'after going back, the page from before may stay for a frame': ["dispatchEvent(new PopStateEvent('popstate')); requestAnimationFrame(() => requestAnimationFrame(() => ((text.hidden = true), soon(() => (text.hidden = false)))))"],
  'what blinks on the page that is back is noticed': ["dispatchEvent(new PopStateEvent('popstate')); fallback.remove(); soon(() => ((text.hidden = true), soon(() => (text.hidden = false))))", /"Hello there" was gone/],
  'also when that is the same page': ["dispatchEvent(new PopStateEvent('popstate')); setTimeout(() => ((text.hidden = true), soon(() => (text.hidden = false))), 600)", /"Hello there" was gone/],
  'a button may say something else meanwhile': ["button.textContent = 'Saving…'; soon(() => (button.textContent = 'Save it'))"],
};
const browser = await launch();
try {
  await Promise.all(
    Object.entries(CASES).map(async ([name, [change, expected]]) => {
      const page = await browser.newPage();
      const problems = watch(page, MOMENT);
      const body = `<!DOCTYPE html><html><head><meta charset="utf-8"><title>Films</title></head><body><p id="fallback">Loading it</p><p id="text">Hello there</p><button id="button">Save it</button>
        <script>const [fallback, text, button] = ['fallback', 'text', 'button'].map((id) => document.getElementById(id));
        // Not before the watcher has seen the page as it is now.
        const soon = (change) => setTimeout(() => requestAnimationFrame(() => requestAnimationFrame(change)), 60);
        setTimeout(() => soon(() => { ${change}; setTimeout(() => soon(() => (window.done = true)), ${MOMENT * 1.75}) }), 200)</script></body></html>`;
      await page.route('**/*', (route) => route.fulfill({ contentType: 'text/html', body }));
      await page.goto('http://flicker.test/');
      await page.waitForFunction('window.done');
      check(name, expected ? problems.length === 1 && expected.test(problems[0]) : problems.length === 0, problems.join(' | '));
    }),
  );
} finally {
  await browser.close();
}
finish();
