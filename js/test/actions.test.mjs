// What the browser checks of the example do not reach. Run with `npm test`.
import assert from 'node:assert/strict';
import test from 'node:test';

const { router } = await import('@inertiajs/react');
const { ActionError, serverAction } = await import('../dist/action.js');
const { callServer } = await import('../dist/actions.js');
globalThis.document = { cookie: '' }; // After Inertia's client, which expects a real one.
globalThis.location = new URL('http://app.test/page');

const sent = [];
const answers = (answer, fields = {}) => {
  globalThis.fetch = async (_, { body, headers }) => {
    sent.push({ ...JSON.parse(body), type: headers['Content-Type'] });
    return { ok: true, status: 200, redirected: false, url: 'http://app.test/login', json: async () => answer, ...fields };
  };
};

test('an answer that is not from inertia-rsc is an error', async () => {
  answers({ hello: 1 });
  await assert.rejects(callServer('a', []), ActionError);
  answers({ result: 1 }, { redirected: true });
  await assert.rejects(callServer('a', []), /http:\/\/app\.test\/login/);
  answers(null);
  await assert.rejects(callServer('a', []), ActionError);
});

test('arguments are sent as JSON, and in a type that Laravel does not read', async () => {
  answers({});
  const form = new FormData();
  form.append('box', 'a');
  form.append('box', 'b');
  const date = new Date(0);
  await assert.rejects(callServer('a', [{ form, date, gone: undefined }, undefined, [1, null]]));
  assert.deepEqual(sent.at(-1), {
    id: 'a',
    args: [{ form: { $form: [['box', 'a'], ['box', 'b']] }, date: '1970-01-01T00:00:00.000Z' }, null, [1, null]],
    type: 'application/x-rsc-action',
  });
});

test('a value that JSON would silently change is refused before anything is sent', async () => {
  answers({});
  const file = new FormData();
  file.append('file', new Blob(['x']));
  const before = sent.length;
  for (const value of [new Map(), new Set(), () => {}, NaN, 1n, 2 ** 53, Symbol('x'), { deep: [new Map()] }, new (class Venue {})()]) {
    await assert.rejects(callServer('a', [value]), /cannot receive this value/);
  }
  await assert.rejects(callServer('a', [file]), /files/);
  assert.equal(sent.length, before);
});

test('calls run one at a time, also after one that failed', async () => {
  const order = [];
  globalThis.fetch = async (_, { body }) => {
    const { id } = JSON.parse(body);
    order.push(`${id} starts`);
    await new Promise((resolve) => setTimeout(resolve, 10));
    order.push(`${id} ends`);
    return { ok: false, status: 500, json: async () => ({}) };
  };
  await Promise.allSettled([callServer('a', []), callServer('b', [])]);
  assert.deepEqual(order, ['a starts', 'a ends', 'b starts', 'b ends']);
});

test('pages that were fetched before the action are forgotten', async (t) => {
  const flush = t.mock.method(router, 'flushAll', () => {});
  t.mock.method(router, 'reload', () => assert.equal(flush.mock.callCount(), 1));
  answers({ result: 7 });
  assert.equal(await serverAction('a')(1), 7);
  assert.equal(flush.mock.callCount(), 1);
});

test('a redirect to another site does not hold up later calls', async (t) => {
  t.mock.method(router, 'flushAll', () => {});
  t.mock.method(router, 'reload', () => {});
  const left = [];
  globalThis.location = Object.assign(new URL('http://app.test/page'), { assign: (url) => left.push(url.href) });
  globalThis.addEventListener = () => {};
  answers({ redirect: 'https://pay.test/' });
  void callServer('a', []);
  await new Promise((resolve) => setTimeout(resolve, 5));
  answers({ result: 2 });
  assert.equal(await callServer('b', []), 2);
  assert.deepEqual(left, ['https://pay.test/']);
});

test('a redirect to a script is refused', async () => {
  answers({ redirect: 'javascript:alert(1)' });
  await assert.rejects(callServer('a', []), /cannot redirect/);
});
