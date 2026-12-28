// Pages fetched in advance: what is fetched, how often, and when it is thrown away.
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import test, { mock } from 'node:test';

registerHooks({
  load: (url, context, next) =>
    url.endsWith('/dist/clients.js') ? { format: 'module', shortCircuit: true, source: "export const clients = {}, build = 'b', dev = false;" } : next(url, context),
});
globalThis.location = new URL('http://app.test/');
globalThis.document = Object.assign(new EventTarget(), { cookie: '' });
const { router } = await import('@inertiajs/react');
router.resolveComponent = async () => {}; // There is no app here.
const { fetchShell, forgetShells, isVisiting, renewShell, shellOf, visitEnds, visitStarts } = await import('../dist/shells.js');

mock.timers.enable({ apis: ['setTimeout'] }); // A shell is kept for minutes.

let sent = [];
let answer = (url) => url;
globalThis.fetch = async (url) => {
  const { pathname, search } = new URL(url);
  sent.push(pathname + search);
  await new Promise(setImmediate);
  return new Response(JSON.stringify({ component: 'P', props: {}, url: answer(pathname + search) }), { headers: { 'X-Inertia': 'true' } });
};
const settled = async () => { for (let i = 0; i < 30; i++) await new Promise(setImmediate); };

test('once for each address, and not after a redirect', async () => {
  fetchShell('/a#top', null);
  fetchShell('/a', null);
  answer = (url) => (url === '/b' ? '/login' : url);
  fetchShell('/b', null);
  await settled();
  answer = (url) => url;
  assert.deepEqual(sent, ['/a', '/b']);
  assert.equal(shellOf('/a').component, 'P');
  assert.equal(shellOf('/b'), undefined);
});

test('one that was on its way during a change is fetched again', async () => {
  sent = [];
  fetchShell('/c', null);
  await new Promise(setImmediate);
  forgetShells();
  assert.equal(shellOf('/a'), undefined);
  await settled();
  assert.deepEqual(sent, ['/c', '/c']);
  assert.ok(shellOf('/c'));
});

test('a link that stays in view does not fetch it for ever', async () => {
  fetchShell('/d', null);
  await settled();
  mock.timers.tick(5 * 60_000);
  assert.equal(shellOf('/d'), undefined);
  sent = [];
  fetchShell('/d', null);
  await settled();
  assert.deepEqual(sent, []);
  renewShell('/d');
  fetchShell('/d', null);
  await settled();
  assert.deepEqual(sent, ['/d']);
});

test('the end of an earlier visit is not the end of this one', () => {
  visitStarts({ id: 1 });
  visitStarts({ id: 2 });
  visitEnds({ id: 1 });
  assert.ok(isVisiting());
  visitEnds({ id: 2 });
  assert.ok(!isVisiting());
  visitStarts({ id: 3 }); // The app stops it.
  mock.timers.tick(3000);
  assert.ok(!isVisiting());
});
