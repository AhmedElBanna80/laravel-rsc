// An action that redirects ends when the next page is on screen. It must always end: later actions wait for it.
import assert from 'node:assert/strict';
import test from 'node:test';
import { createElement as h, isValidElement } from 'react';

import { isOnScreen, nextOnScreen } from '../dist/on-screen.js';
import { keeping } from '../dist/pages.js';

const isSettled = (promise) => Promise.race([promise.then(() => true), new Promise((resolve) => setTimeout(resolve, 5, false))]);

test('an app that never tells which page is on screen does not wait', async () => {
  assert.equal(await isSettled(nextOnScreen()()), true);
});

test('it waits for the next page', async () => {
  isOnScreen({ url: '/sign-in' });
  const shown = nextOnScreen()();
  assert.equal(await isSettled(shown), false);
  isOnScreen({ url: '/teams/1' });
  assert.equal(await isSettled(shown), true);
});

test('a page that was there before anyone asked counts too', async () => {
  const shown = nextOnScreen();
  isOnScreen({ url: '/' });
  assert.equal(await isSettled(shown()), true);
});

test('who tells it is outside every layout, also of one that takes the page in a prop', () => {
  const Page = () => null;
  const Shell = () => null;
  const { children } = keeping({});
  const tellers = [
    (page) => page,
    (page) => h(Shell, null, page),
    (page) => h(Shell, { body: page }),
  ].map((layout) => children({ Component: Page, key: 1, renderPage: () => layout(h(Page, { key: 1 })) }).props.children.at(-1));
  assert.equal(tellers.every(isValidElement), true);
  assert.deepEqual(tellers.map(({ type }) => type.name), ['OnScreen', 'OnScreen', 'OnScreen']);
});
