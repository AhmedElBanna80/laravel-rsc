// What the built-in `<Head>` gives to Inertia, seen in the HTML that Inertia makes of it.
import assert from 'node:assert/strict';
import test from 'node:test';

import { createInertiaApp } from '@inertiajs/react';
import { createElement as h } from 'react';
import { renderToString } from 'react-dom/server';

import Head, { holdingHead } from '../dist/head.js';

const headOf = async (...children) => {
  const page = { component: 'P', props: { errors: {} }, url: '/', version: null, flash: {} };
  const { head } = await createInertiaApp({ page, render: renderToString, resolve: () => () => h(Head, null, ...children), setup: ({ App, props }) => h(App, props) });
  return head.join('\n');
};

test('a title in pieces is one text, and stays text', async () => {
  const html = await headOf(h('title', null, 'A </title><script>', 7, [' & b']));
  assert.match(html, /<title data-inertia="">A &lt;\/title&gt;&lt;script&gt;7 &amp; b<\/title>/);
});

test('attributes without a value are left out', async () => {
  const html = await headOf(h('meta', { name: 'description', content: null }), h('meta', { httpEquiv: 'refresh', content: '"5' }), h('link', { rel: 'icon', href: undefined }));
  assert.doesNotMatch(html, /null|undefined|httpEquiv/);
  assert.match(html, /http-equiv="refresh"/);
  assert.match(html, /content="&quot;5"/);
});

test('one description, but every picture and every colour', async () => {
  const meta = (props) => h('meta', props);
  const html = await headOf(
    meta({ name: 'description', content: 'old' }), meta({ name: 'description', content: 'new' }),
    meta({ property: 'og:image', content: 'a.jpg' }), meta({ property: 'og:image', content: 'b.jpg' }),
    meta({ name: 'theme-color', media: '(prefers-color-scheme: light)', content: 'white' }), meta({ name: 'theme-color', media: '(prefers-color-scheme: dark)', content: 'black' }),
  );
  assert.doesNotMatch(html, /old/);
  for (const text of ['new', 'a.jpg', 'b.jpg', 'white', 'black']) assert.ok(html.includes(text), `${text}\n${html}`);
});

test('the head of the document is held until the page has its own', () => {
  const tag = (outerHTML, textContent) => ({ outerHTML, textContent });
  const title = tag('<title data-inertia="">Films - Shop</title>', 'Films - Shop');
  globalThis.document = { head: { querySelector: () => title, querySelectorAll: () => [title] } };
  const own = { initialPage: { url: '/' }, serverHead: true };
  assert.equal(holdingHead(own), own);
  const props = holdingHead({ initialPage: { url: '/' }, titleCallback: (text) => `${text} - Shop` });
  assert.deepEqual(props.serverHead({ url: '/' }), [title.outerHTML]);
  // It is not made twice, and another title is.
  assert.equal(props.titleCallback('Films - Shop'), 'Films - Shop');
  assert.equal(props.titleCallback('Films'), 'Films - Shop');
  assert.deepEqual(props.serverHead({ url: '/other' }), []);
  assert.deepEqual(props.serverHead({ url: '/' }), []);
  delete globalThis.document;
});
