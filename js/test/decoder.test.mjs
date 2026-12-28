// What cannot be seen in a page of the example. Run with `npm test`.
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

const { decodeDocument } = await import('../dist/decoder.js');
const { followDocument } = await import('../dist/rows.js');
const scripts = await import('../dist/clients.js');
globalThis.document = { readyState: 'complete' }; // After Inertia's client, which expects a real one.

const content = (fields) => ({ $rsc: 2, build: 'b', dev: false, url: '/', ...fields });

test('the same open content in two props is decoded once', async () => {
  globalThis.__rsc = [[1, '1:"late"\n'], [1, null]];
  const twice = [1, 2].map(() => content({ flight: '0:["$","p",null,{"children":"$L1"}]\n', open: 1, id: 'x' }));
  const { trees: [a, b] } = decodeDocument(twice);
  assert.equal((await a).type, 'p');
  assert.equal(await a, await b);
});

test('a promise is given its value when that arrives, or its failure', async () => {
  const flight = '0:["$","p",null,{"now":"$@1","later":"$@2","never":"$@3"}]\n1:[{"id":7}]\n';
  globalThis.__rsc = [[1, '2:"$$5"\n'], [1, '3:E{"digest":"D-1","name":"Error","message":"","stack":[],"env":"Server"}\n'], [1, null]];
  const { trees: [tree], rows } = decodeDocument([content({ flight, open: 1, id: 'p' })]);
  followDocument(rows);
  const { now, later, never } = (await tree).props;
  assert.deepEqual(await now, [{ id: 7 }]);
  assert.equal(await later, '$5');
  await assert.rejects(Promise.resolve(never), { digest: 'D-1' });
});

test('a client component whose code failed to load is loaded again next time', async () => {
  let calls = 0;
  scripts.clients.Late = {
    load: async () => {
      if (++calls === 1) throw new Error('offline');
      return { default: () => null };
    },
  };
  await assert.rejects(globalThis.__webpack_require__('Late'));
  await globalThis.__webpack_require__('Late');
  assert.equal(calls, 2);
});
