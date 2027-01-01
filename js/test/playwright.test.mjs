// The helpers for an app's own tests in a browser. What they see in a page is checked in the browser, in the examples.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

import { barriers, hydrated, streamed } from '../dist/playwright.js';

const dist = new URL('../dist/', import.meta.url);
const read = (file) => readFileSync(new URL(file, dist), 'utf8');

test('they bring nothing, and nothing of an app brings them', () => {
  assert.doesNotMatch(read('playwright.js').replaceAll(/\/\*[\s\S]*?\*\//g, ''), /^\s*import\b|\bimport\(|\bfrom '/m);
  const scripts = readdirSync(dist, { recursive: true }).filter((file) => file.endsWith('.js'));
  assert.ok(scripts.length > 30);
  assert.deepEqual(scripts.filter((file) => /playwright\.js['"]/.test(read(file))), []);
});

test('a time limit says what was missing, and keeps what Playwright says', async () => {
  const late = Object.assign(new Error('page.waitForFunction: Timeout 5ms exceeded.'), { name: 'TimeoutError' });
  const page = { waitForFunction: async (_run, _argument, options) => { assert.deepEqual(options, { timeout: 5 }); throw late; } };
  await assert.rejects(hydrated(page, '.search', { timeout: 5 }), { name: 'TimeoutError', message: /^React has not taken over `\.search`, or it is not there\.\n.*Timeout 5ms/ });
});

test('another error stays as it is', async () => {
  const gone = new Error('Target page has been closed');
  await assert.rejects(streamed({ waitForFunction: () => Promise.reject(gone) }), (error) => error === gone && error.message === 'Target page has been closed');
});

test('axe comes from the app, and is put into a page once', async () => {
  let has = false;
  const given = [];
  const page = {
    evaluate: async (run) => {
      if (typeof run === 'string') return void (given.push(run), (has = true));
      if (String(run).includes("'axe' in window")) return has;
      if (String(run).includes('axe.run')) return { found: [], undecided: [] };
    },
  };
  await barriers(page, { source: 'the source of axe' });
  assert.deepEqual(await barriers(page, { source: 'the source of axe' }), { found: [], undecided: [] });
  assert.deepEqual(given, ['the source of axe']);
});

/** What the helper sees in a page whose React has these notes: one tree for each root. */
async function sees(helper, ...roots) {
  let answer;
  const page = { waitForFunction: async (run, argument) => void (answer = run(argument)) };
  globalThis.document = { querySelectorAll: () => roots.map((current) => ({ id: 'app', __reactContainer$x: { stateNode: { current } } })) };
  try {
    await helper(page);
  } finally {
    delete globalThis.document;
  }
  return answer;
}
const fiber = (tag, memoizedState = null, child = null, sibling = null) => ({ tag, memoizedState, child, sibling });
const root = (child, isDehydrated = false) => fiber(3, { isDehydrated }, child);
const [SUSPENSE, OFFSCREEN, ACTIVITY, DIV] = [13, 22, 31, 5];
const html = (data) => ({ dehydrated: { data } });

test('when a page belongs to React, and when its slow parts are there', async () => {
  const waiting = fiber(SUSPENSE, { dehydrated: null });
  for (const [what, roots, isHydrated, isStreamed] of [
    ['no app yet', [], false, false],
    ['nothing is taken over', [root(fiber(DIV), true)], false, false],
    ['nothing is drawn yet', [root(null)], false, false],
    ['all of it', [root(fiber(DIV, null, fiber(SUSPENSE)))], true, true],
    ['a second root that draws nothing', [root(fiber(DIV)), root(null)], true, true],
    ['a second root that is not taken over', [root(fiber(DIV)), root(fiber(DIV), true)], false, false],
    ['a slow part that the server still sends', [root(fiber(SUSPENSE, html('$?')))], true, false],
    ['one of a visit', [root(fiber(DIV, null, fiber(DIV), waiting))], true, false],
    ['one that has come, and is not taken over', [root(fiber(SUSPENSE, html('$')))], false, false],
    ['the page in `keepPages`, which comes after the rest', [root(fiber(ACTIVITY, html('&')))], false, false],
    ['a page that is kept, and hidden, with a slow part', [root(fiber(ACTIVITY, null, fiber(OFFSCREEN, {}, waiting), fiber(ACTIVITY, null, fiber(OFFSCREEN, null, fiber(DIV)))))], true, true],
    ['the page beside it', [root(fiber(ACTIVITY, null, fiber(OFFSCREEN, {}), fiber(ACTIVITY, null, fiber(OFFSCREEN, null, waiting))))], true, false],
  ]) {
    assert.equal(await sees(hydrated, ...roots), isHydrated, `hydrated: ${what}`);
    assert.equal(await sees(streamed, ...roots), isStreamed, `streamed: ${what}`);
  }
});
