// What cannot be seen in a page of the example. Run with `npm test`.
import assert from 'node:assert/strict';
import test from 'node:test';

const { decodeDocument } = await import('../dist/decoder.js');
const { lazyClient, registerClientComponents } = await import('../dist/registry.js');
globalThis.document = { readyState: 'complete' }; // After Inertia's client, which expects a real one.

const content = (fields) => ({ $rsc: 2, build: 'b', dev: false, url: '/', ...fields });

test('the same open content in two props is decoded once', async () => {
  globalThis.__rsc = [[1, '1:"late"\n'], [1, null]];
  const twice = [1, 2].map(() => content({ flight: '0:["$","p",null,{"children":"$L1"}]\n', open: 1, id: 'x' }));
  const [a, b] = decodeDocument(twice);
  assert.equal((await a).type, 'p');
  assert.equal(await a, await b);
});

test('a client component whose code failed to load is loaded again next time', async () => {
  let calls = 0;
  registerClientComponents({
    Late: lazyClient(async () => {
      if (++calls === 1) throw new Error('offline');
      return { default: () => null };
    }),
  });
  await assert.rejects(globalThis.__webpack_require__('Late'));
  await globalThis.__webpack_require__('Late');
  assert.equal(calls, 2);
});
