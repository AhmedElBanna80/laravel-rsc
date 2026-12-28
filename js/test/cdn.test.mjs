// Visits at an address of their own, for CDNs that ignore `Vary`.
import assert from 'node:assert/strict';
import test from 'node:test';

globalThis.location = new URL('http://app.test/');
const { addressed, seen, throughCdn } = await import('../dist/cdn.js');
const visit = (url, more = {}) => ({ method: 'get', url, headers: { 'X-Inertia': true, 'X-Inertia-Version': 'v 1', ...more } });

test('nothing changes in an app without pages for a CDN', () => {
  seen({});
  const config = visit('/a');
  assert.equal(addressed(config), config);
});

test('when the CDN gives the document, the visit is sent again to its own address', async () => {
  const sent = [];
  const send = async ({ url }) => {
    sent.push(url);
    return { headers: url.includes('_rsc=') ? { 'x-inertia': 'true' } : { 'x-rsc-stored': 'hit' } };
  };
  const answer = await throughCdn(visit('/a?b=%20c'), send);
  assert.ok(answer.headers['x-inertia']);
  assert.deepEqual(sent, ['/a?b=%20c', 'http://app.test/a?b=%20c&_rsc=v%201']);
  // From now on at once.
  await throughCdn(visit('/a'), send);
  assert.deepEqual(sent.slice(2), ['http://app.test/a?_rsc=v%201']);
});

test('what is of one visitor never has the address of what is shared', () => {
  for (const name of ['X-Rsc-Own', 'X-Rsc-Slot', 'X-Inertia-Partial-Component']) {
    const [one, two] = [addressed(visit('/a', { [name]: '1' })).url, addressed(visit('/a', { [name]: '1' })).url];
    assert.match(one, /_rsc=own-/);
    assert.notEqual(one, two);
  }
  const form = { ...visit('/a'), method: 'post' };
  assert.equal(addressed(form), form);
  const other = { method: 'get', url: '/api', headers: {} };
  assert.equal(addressed(other), other);
});

test('slow parts that are asked for again are not at the address of the document', async () => {
  const { requestRows } = await import('../dist/rows.js');
  let sent;
  globalThis.fetch = async (url) => ((sent = url), new Response('', { headers: { 'Content-Type': 'application/x-ndjson' } }));
  await requestRows({ add() {}, stop() {} }, { url: '/a?b=1', build: 'b' }, 'v 1', new AbortController().signal);
  assert.match(sent, /\/a\?b=1&_rsc=own-/);
});
