// Notices what a visitor would see flicker. A fallback may go, and what is under it may move down. But a text that
// is gone for a moment and then back at the same address, or that moves away and back, is a defect. It says so in
// the browser's console, where every check that uses `watch` finds it.

/** Runs in the page. `moment`: what takes longer was on purpose, such as a dialog that someone opens again. */
export function noticeFlicker(moment) {
  if (window.top !== window) return;
  /** By text: where it is now, since when it is gone, and the `trail` of places that it has just left. */
  const known = new Map();
  let address = location.href;
  /** The title now, and those that it has just had. */
  let title = '';
  let titles = [];
  // Another page has other texts in other places. One that is quickly left again brings them back.
  const forget = () => {
    address = location.href;
    known.clear();
    title = '';
    titles = [];
  };
  /** All texts of the last frame. */
  let last;
  /** After going back: the texts of the page from before, and since when. It can stay for some frames. */
  let leaving;
  addEventListener('popstate', () => {
    leaving = { all: last, since: performance.now() };
    forget();
  });
  const say = (what) => console.warn(`flicker: ${what}, at ${location.pathname}${location.search}, ${Math.round(performance.now())} ms after the document`);

  // The title changes between two frames too, and the tab shows it.
  new MutationObserver(() => {
    if (location.href !== address) forget();
    if (document.title === title) return;
    const now = performance.now();
    titles = [...titles.filter(({ left }) => now - left < moment), { text: title, left: now }];
    title = document.title;
    const before = title && titles.find(({ text }) => text === title);
    if (before) say(`the title "${title}" was gone for ${Math.round(now - before.left)} ms`);
  }).observe(document, { childList: true, subtree: true, characterData: true });

  const look = () => {
    requestAnimationFrame(look);
    if (!document.body) return;
    const now = performance.now();
    if (location.href !== address) forget();
    const seen = new Map();
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const text = walker.currentNode.data.trim();
      const parent = walker.currentNode.parentElement;
      // A button says "Saving…" and then "Save" again, and what is typed is the visitor's.
      if (text.length < 3 || !parent.checkVisibility({ visibilityProperty: true }) || parent.closest('button, script, style, textarea, [aria-live], [role=status]')) continue;
      // Two of the same cannot be told apart.
      seen.set(text, seen.has(text) ? undefined : parent);
    }
    // When something else came or went, that is why the rest moved.
    const all = [...seen.keys()].join();
    last = all;
    if (leaving?.all === all && now - leaving.since < 300) return;
    leaving = undefined;
    for (const [text, parent] of seen) {
      const was = known.get(text);
      const at = parent && [parent.getBoundingClientRect()].map(({ left, top }) => `${Math.round(left + scrollX)},${Math.round(top + scrollY)}`)[0];
      if (was?.gone && now - was.gone < moment) say(`"${text.slice(0, 40)}" was gone for ${Math.round(now - was.gone)} ms`);
      if (!was || was.gone || !at || !was.at) known.set(text, { at, all, trail: [] });
      else if (at !== was.at) {
        const trail = [...was.trail.filter(({ left }) => now - left < moment), { at: was.at, all: was.all, left: now }];
        if (trail.some((before) => before.at === at && before.all === all)) say(`"${text.slice(0, 40)}" jumped from ${at} to ${was.at} and back`);
        known.set(text, { at, all, trail });
      } else was.all = all;
    }
    for (const [text, was] of known) if (!seen.has(text)) was.gone ||= now;
  };
  requestAnimationFrame(look);
}
