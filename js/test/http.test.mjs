// What an app may notice of the HTTP client that takes the place of Inertia's own.
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import test from 'node:test';

// What the Vite plugin does.
registerHooks({
  load: (url, context, next) =>
    url.endsWith('/dist/clients.js')
      ? { format: 'module', shortCircuit: true, source: "export const clients = {}, build = 'b', dev = false;" }
      : next(url, context),
});

const { http } = await import('@inertiajs/react');
const { HttpCancelledError, HttpNetworkError, HttpResponseError } = await import('@inertiajs/core');
const { extendClient } = await import('../dist/http.js');
extendClient();

const visit = (more) => http.getClient().request({ method: 'get', url: 'http://app.test/page?a=1', data: null, headers: { 'X-Inertia': true }, ...more });

test('what an app adds to a request is sent, once', async () => {
  let runs = 0;
  const remove = http.onRequest((config) => ({ ...config, params: { locale: 'nl', run: ++runs }, headers: { ...config.headers, 'X-Mine': 'yes' } }));
  let sent;
  globalThis.fetch = async (url, { headers, signal }) => (signal.throwIfAborted(), (sent = { url, headers }), new Response('{}'));
  await visit();
  assert.equal(sent.url, 'http://app.test/page?a=1&locale=nl&run=1');
  assert.equal(sent.headers['X-Mine'], 'yes');
  await assert.rejects(visit({ signal: AbortSignal.abort() }));
  assert.equal(runs, 2);
  remove();
});

test("failures are Inertia's own errors, for the visit and for the app", async () => {
  const seen = [];
  const remove = http.onError((error) => void seen.push(error));
  globalThis.fetch = async () => { throw new TypeError('Failed to fetch'); };
  await assert.rejects(visit(), (error) => error instanceof HttpNetworkError && error.code === 'ERR_NETWORK');
  globalThis.fetch = async (_, { signal }) => new Promise((_, reject) => signal.addEventListener('abort', () => reject(signal.reason)));
  const leaving = new AbortController();
  setTimeout(() => leaving.abort());
  await assert.rejects(visit({ signal: leaving.signal }), HttpCancelledError);
  globalThis.fetch = async () => new Response('On fire', { status: 500 });
  await assert.rejects(visit(), (error) => error instanceof HttpResponseError && error.response.data === 'On fire');
  assert.deepEqual(seen.map(({ name }) => name), ['HttpNetworkError', 'HttpCancelledError', 'HttpResponseError']);
  remove();
});
