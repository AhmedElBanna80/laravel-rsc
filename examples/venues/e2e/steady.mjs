// Notices what a visitor would see flicker. A fallback may go, and what is under it may move down. But a text that
// is gone for a moment and then back at the same address, or that moves away and back, is a defect. It says so in the browser's console, where
// every check that uses `watch` finds it.

/** Runs in the page. `moment`: what takes longer was on purpose, such as a dialog that someone opens again. */
export function noticeFlicker(moment) {
  if (window.top !== window) return;
  /** By text: where it was before, since when it is gone or elsewhere, and where it is now. */
  const known = new Map();
  let address = location.href;
  let title = '';
  let titleGone = 0;
  // Another page has other texts in other places. One that is quickly left again brings them back.
  const forget = () => {
    address = location.href;
    known.clear();
    titleGone = 0;
  };
  addEventListener('popstate', forget);
  const say = (what) => console.warn(`flicker: ${what}`);

  // The title changes between two frames too, and the tab shows it.
  new MutationObserver(() => {
    if (location.href !== address) forget();
    if (document.title === title) {
      if (titleGone && performance.now() - titleGone < moment) say(`the title "${title}" was gone for ${Math.round(performance.now() - titleGone)} ms`);
      titleGone = 0;
    } else if (document.title === '') titleGone ||= performance.now();
    else {
      title = document.title;
      titleGone = 0;
    }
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
    for (const [text, parent] of seen) {
      const was = known.get(text);
      const at = parent && [parent.getBoundingClientRect()].map(({ left, top }) => `${Math.round(left + scrollX)},${Math.round(top + scrollY)}`)[0];
      if (was?.gone && now - was.gone < moment) say(`"${text.slice(0, 40)}" was gone for ${Math.round(now - was.gone)} ms`);
      if (!was || was.gone || !at || !was.at) known.set(text, { at, all });
      else if (at !== was.at) {
        if (at === was.before && all === was.allBefore && now - was.moved < moment) say(`"${text.slice(0, 40)}" jumped from ${at} to ${was.at} and back`);
        known.set(text, { at, all, before: was.at, allBefore: was.all, moved: now });
      } else was.all = all;
    }
    for (const [text, was] of known) if (!seen.has(text)) was.gone ||= now;
  };
  requestAnimationFrame(look);
}
