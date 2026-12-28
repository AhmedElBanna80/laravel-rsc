// Run with `npm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const { default: inertiaRsc } = await import('../dist/vite.js');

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

test('a missing folder is an error only when it was asked for', () => {
  assert.throws(() => clients({ clientDir: 'resources/js/nothing' }), /does not exist/);
  const plugin = inertiaRsc();
  plugin.configResolved({ root: '/nowhere', command: 'build' });
  const code = plugin.load.call({ environment: { config: { consumer: 'client' } } }, '\0inertia-rsc:clients');
  assert.match(code, /export const clients = \{ {2}\};/);
});

test("the app's own entry files are kept", () => {
  const entries = (config) => inertiaRsc().config.handler(config, { command: 'serve' }).optimizeDeps.entries;
  const folder = 'resources/js/components/**/*.{tsx,jsx}';
  assert.deepEqual(entries({ build: { rolldownOptions: { input: ['app.tsx'] } } }), ['app.tsx', folder]);
  assert.deepEqual(entries({ optimizeDeps: { entries: 'mine.tsx' } }), ['mine.tsx', folder]);
});

test('a misspelled lazy component stops the build', () => {
  assert.throws(() => clients({ lazy: ['FavouriteButton'] }), /FavouriteButton, which is not in/);
});

test('a service for pictures, and the cause of a measurement, only when asked for', () => {
  const importer = fileURLToPath(new URL('../dist/image.js', import.meta.url));
  const context = { environment: { config: { consumer: 'client' } }, resolve: (id) => id, error: (message) => { throw new Error(message); } };
  const plugin = (options) => {
    const made = inertiaRsc(options);
    made.configResolved({ root: fileURLToPath(new URL('.', import.meta.url)), command: 'build' });
    return { resolve: (id, from = importer) => made.resolveId.call(context, id, from), load: (id) => made.load.call(context, id) };
  };
  assert.equal(plugin().resolve('./image-loader.js'), undefined);
  assert.equal(plugin().resolve('web-vitals'), undefined);
  const own = plugin({ imageLoader: 'vite.test.mjs', webVitalsAttribution: true });
  assert.match(own.load(own.resolve('./image-loader.js')), /^export \{ default as loader \} from ".*\/vite\.test\.mjs";$/);
  assert.equal(own.resolve('web-vitals'), 'web-vitals/attribution');
  assert.equal(own.resolve('web-vitals', '/app/other.js'), undefined);
  const gone = plugin({ imageLoader: 'gone.js' });
  assert.throws(() => gone.load(gone.resolve('./image-loader.js')), /`imageLoader` does not exist/);
});

test('a change to an .rsx file renews the style sheet that Tailwind makes of it, and not the page', () => {
  const css = { type: 'css', id: '/app/app.css' };
  const rsx = { type: 'asset', importers: new Set([css]) };
  const update = (options, file) => {
    const plugin = inertiaRsc(options);
    plugin.configResolved({ root: '/app', command: 'serve' });
    const context = { environment: { name: 'client', moduleGraph: { getModuleById: () => undefined } } };
    return plugin.hotUpdate.call(context, { type: 'update', file, modules: [rsx], server: {} });
  };
  const serve = 'cargo run -- serve';
  assert.deepEqual(update({ serve }, '/app/resources/rsx/page.rsx'), [css]);
  assert.equal(update({ serve }, '/app/resources/views/app.html'), undefined);
  assert.equal(update({}, '/app/resources/rsx/page.rsx'), undefined);
});

test('the file for Node is called as Laravel expects, unless the app names it', () => {
  const output = (build, isSsrBuild = true) => inertiaRsc().config.handler({ build }, { command: 'build', isSsrBuild }).build?.rolldownOptions.output;
  assert.deepEqual(output(undefined), { entryFileNames: 'app.js' });
  assert.equal(output({ rolldownOptions: { output: { entryFileNames: 'mine.js' } } }), undefined);
  assert.equal(output(undefined, false), undefined);
});
