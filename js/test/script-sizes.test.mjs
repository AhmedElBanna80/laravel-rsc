// How large the scripts of a page are, in a real build, and a limit for it.
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';

import { build, createLogger } from 'vite';

const { default: inertiaRsc } = await import('../dist/vite.js');
const { inWords, overLimit, sizesOf } = await import('../dist/script-sizes.js');

/** Text that hardly gets smaller, so that sizes are known. */
const noise = (kB, seed) => {
  let text = '';
  for (let x = seed; text.length < kB * 1000; ) text += ((x = (x * 48271) % 2147483647) % 36).toString(36);
  return JSON.stringify(text);
};

/** An app with an entry file, two pages that share something, and a component of `lazy`. */
function app(t) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'inertia-rsc-sizes-')));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const files = {
    'resources/js/app.tsx': `import * as registry from '${fileURLToPath(new URL('../dist/registry.js', import.meta.url))}';
      console.log(${noise(20, 1)}, registry); const pages = import.meta.glob('./pages/*.tsx'); pages['./pages/' + location.hash + '.tsx']();`,
    'resources/js/pages/Big.tsx': `import shared from '../shared'; console.log(${noise(30, 2)}, shared);`,
    'resources/js/pages/Small.tsx': "import shared from '../shared'; console.log(shared);",
    'resources/js/shared.ts': `export default ${noise(5, 3)};`,
    'resources/js/components/Chart.tsx': `export default function Chart() { return ${noise(9, 4)}; }`,
    'resources/js/components/Plain.tsx': "export default function Plain() { void import('heavy'); return null; }",
    'node_modules/heavy/index.js': `export default ${noise(12, 5)};`,
    'node_modules/heavy/index.d.ts': 'declare const text: string; export default text;',
    'node_modules/heavy/package.json': '{ "name": "heavy", "type": "module", "exports": "./index.js" }',
    'resources/css/app.css': 'p { color: red }',
  };
  for (const [name, content] of Object.entries(files)) {
    mkdirSync(dirname(join(root, name)), { recursive: true });
    writeFileSync(join(root, name), content);
  }
  const packages = fileURLToPath(new URL('../../node_modules', import.meta.url));
  for (const name of readdirSync(packages).filter((name) => !name.startsWith('.'))) symlinkSync(join(packages, name), join(root, 'node_modules', name));
  const told = [];
  const logger = { ...createLogger('silent'), info: (text) => void told.push(text) };
  const run = (options, ssr = false) =>
    build({
      root, configFile: false, customLogger: logger, plugins: [inertiaRsc({ lazy: ['Chart'], ...options })],
      build: { ssr, outDir: 'out', emptyOutDir: true, rolldownOptions: { input: ssr ? ['resources/js/app.tsx'] : ['resources/js/app.tsx', 'resources/css/app.css'] } },
    });
  return { root, run, told: () => told.filter((text) => text.startsWith('inertia-rsc: the scripts')) };
}

test('a build tells what every page loads, and what a page and a lazy component add', async (t) => {
  const { root, run, told } = app(t);
  await run();
  const [text] = told();
  const sizes = Object.fromEntries([...text.matchAll(/^ *(?:\+ )?([\d.]+) kB {2}(.+)$/gm)].map(([, size, name]) => [name, Number(size)]));
  assert.deepEqual(Object.keys(sizes), ['resources/js/app.tsx, on every page', 'resources/js/pages/Big.tsx', 'the package heavy', '<Chart>', 'resources/js/pages/Small.tsx']);
  // What two pages share counts for both.
  const files = readdirSync(join(root, 'out/assets')).filter((file) => file.endsWith('.js'));
  const size = (name) => gzipSync(readFileSync(join(root, 'out/assets', files.find((file) => file.startsWith(name))))).length / 1000;
  const near = (name, expected) => assert.ok(Math.abs(sizes[name] - expected) < 0.11, `${name}: ${sizes[name]}, and the files are ${expected}`);
  near('resources/js/app.tsx, on every page', size('app'));
  near('resources/js/pages/Big.tsx', size('Big') + size('shared'));
  near('resources/js/pages/Small.tsx', size('Small') + size('shared'));
  near('<Chart>', size('Chart'));
  near('the package heavy', size('heavy'));
});

test('a page over the limit stops the build, which names it', async (t) => {
  const { root, run, told } = app(t);
  const whole = Number(/([\d.]+) kB {2}resources\/js\/app/.exec((await run(), told()[0]))[1]);
  rmSync(join(root, 'out'), { recursive: true });
  await assert.rejects(run({ scriptLimit: Math.ceil(whole) + 15 }), ({ message }) => {
    assert.match(message, /more scripts than the \d+ kB of `scriptLimit`:\n {0,2}a page with resources\/js\/pages\/Big\.tsx loads at least [\d.]+ kB: [\d.]+ kB as every page, and [\d.]+ kB more/);
    assert.doesNotMatch(message, /Small|Chart|heavy/);
    return true;
  });
  assert.throws(() => readdirSync(join(root, 'out/assets')), 'nothing is written');
  await assert.rejects(run({ scriptLimit: 1 }), /every page of resources\/js\/app\.tsx loads [\d.]+ kB/);
  await run({ scriptLimit: 1000 });
});

test('the build for Node has no limit, and tells nothing', async (t) => {
  const { run, told } = app(t);
  await run({ scriptLimit: 1 }, true);
  assert.deepEqual(told(), []);
});

test('a limit that is no number is refused', () => {
  for (const scriptLimit of [0, -1, NaN, '150 kB']) assert.throws(() => inertiaRsc({ scriptLimit }), /`scriptLimit` is a number of kB/);
});

test('files that import each other, and many pages', () => {
  const chunk = (more) => ({ type: 'chunk', code: 'x', imports: [], dynamicImports: [], ...more });
  const pages = Array.from({ length: 13 }, (_, i) => `p${i}.js`);
  const bundle = {
    'app.js': chunk({ isEntry: true, facadeModuleId: 'app.ts', imports: ['a.js', 'react'], dynamicImports: [...pages, 'package.js'] }),
    'a.js': chunk({ imports: ['b.js'] }),
    'b.js': chunk({ imports: ['a.js'] }),
    'package.js': chunk({ isDynamicEntry: true, facadeModuleId: 'hidden' }),
    ...Object.fromEntries(pages.map((name) => [name, chunk({ isDynamicEntry: true, facadeModuleId: name, imports: ['app.js'] })])),
  };
  const sizes = sizesOf(bundle, (module) => (module === 'hidden' ? undefined : module));
  const one = gzipSync('x').length;
  assert.equal(sizes[0].size, 3 * one);
  assert.equal(sizes[0].later.length, 13);
  assert.equal(inWords(sizes).split('\n').length, 2 + 13);
  assert.doesNotMatch(inWords(sizes), /that has it/);
  assert.match(inWords([...sizes, { entry: 'admin.tsx', size: 1, later: [] }]), /admin\.tsx, on every page that has it$/);
  assert.equal(overLimit(sizes, (4 * one - 1) / 1000).length, 13);
  assert.deepEqual(overLimit(sizes, (4 * one) / 1000), []);
});
