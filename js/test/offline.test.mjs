// Requests that wait for the connection, with a network that this test switches.
import assert from 'node:assert/strict';
import test from 'node:test';

const listeners = {};
globalThis.addEventListener = (name, listener) => (listeners[name] ??= new Set()).add(listener);
globalThis.removeEventListener = (name, listener) => listeners[name]?.delete(listener);
globalThis.location = new URL('http://app.test/page');
let up = true;
let checks = 0;
globalThis.fetch = async () => {
  checks++;
  if (!up) throw new TypeError('Failed to fetch');
  return new Response();
};
const { unlessLeaving, watchConnection, whenOnline } = await import('../dist/offline.js');
const send = () => fetch('/x').then(() => 'answer');

test('without the option a failure is a failure', async () => {
  up = false;
  await assert.rejects(whenOnline(send), TypeError);
});

test('it is sent again when the connection is back, at once when the browser says so', async () => {
  watchConnection();
  up = false;
  let sent = 0;
  const answer = whenOnline(() => (sent++, send()));
  await new Promise((resolve) => setTimeout(resolve, 50));
  assert.equal(sent, 1);
  up = true;
  const start = performance.now();
  listeners.online.forEach((listener) => listener());
  assert.equal(await answer, 'answer');
  assert.equal(sent, 2);
  assert.ok(performance.now() - start < 200);
});

test('an answer that is an error is not sent again, and a visit that is left stops waiting', async () => {
  let sent = 0;
  await assert.rejects(whenOnline(() => (sent++, Promise.reject(new Error('status 500')))), /500/);
  assert.equal(sent, 1);
  up = false;
  const abort = new AbortController();
  const left = whenOnline(send, abort.signal);
  setTimeout(() => abort.abort(new Error('left')), 20);
  await assert.rejects(left, /left/);
  up = true;
  listeners.online.forEach((listener) => listener());
});

test('a request that fails while the server can be reached is not sent again', async () => {
  up = true;
  let sent = 0;
  const refused = whenOnline(() => (sent++, Promise.reject(new TypeError('Failed to fetch'))));
  await assert.rejects(refused, /Failed to fetch/);
  assert.equal(sent, 1);
});

test('a request that the browser stops because the page is left is no failure', async () => {
  let settled = false;
  let stop;
  const wait = unlessLeaving(() => new Promise((_, reject) => (stop = reject)), 80);
  void wait.catch(() => {}).finally(() => (settled = true));
  listeners.beforeunload.forEach((listener) => listener());
  stop(new TypeError('Load failed'));
  await new Promise((resolve) => setTimeout(resolve, 30));
  assert.equal(settled, false);
  // The page is still there after all: it was a download, or the visitor chose to stay.
  await assert.rejects(wait, /Load failed/);
  // A listener could keep the page out of the browser's cache for going back.
  assert.equal(listeners.beforeunload.size, 0);

  const start = performance.now();
  await assert.rejects(unlessLeaving(() => Promise.reject(new TypeError('Failed to fetch')), 1000), /Failed/);
  assert.ok(performance.now() - start < 500);
});
