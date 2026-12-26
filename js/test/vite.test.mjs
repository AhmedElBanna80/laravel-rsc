// Run with `npm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const { buildId, default: inertiaRsc } = await import('../dist/vite.js');

test('the build id is the one that Rust computes', () => {
  // The same names and id are in crates/inertia-rsc-build/src/lib.rs.
  assert.equal(buildId(['SearchBox', 'FavoriteButton']), 'f9eac3f0d01217f8');
  assert.notEqual(buildId(['SearchBox']), buildId(['SearchBox', 'FavoriteButton']));
});

function clients(options, { consumer = 'client', command = 'build' } = {}) {
  const root = fileURLToPath(new URL('../../examples/venues', import.meta.url));
  const plugin = inertiaRsc(options);
  plugin.configResolved({ root, command });
  const context = {
    environment: { config: { consumer } },
    error: (message) => {
      throw new Error(message);
    },
  };
  return plugin.load.call(context, '\0inertia-rsc:clients');
}

test('a lazy component is imported when it is used, but in Node at once', () => {
  const lazy = ['FavoriteButton'];
  assert.match(clients({ lazy }), /FavoriteButton: \{ load: \(\) => import\(/);
  assert.match(clients({ lazy }), /import \$SearchBox from/);
  assert.match(clients({ lazy }, { consumer: 'server' }), /import \$FavoriteButton from/);
});

test('a misspelled lazy component stops the build', () => {
  assert.throws(() => clients({ lazy: ['FavouriteButton'] }), /FavouriteButton, which is not in/);
});
