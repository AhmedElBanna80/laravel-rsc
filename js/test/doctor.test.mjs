// `npx inertia-rsc doctor`, on Laravel's own starter app after `init`.
import assert from 'node:assert/strict';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { examine, examinePage, setting } from '../dist/doctor.js';
import { init } from '../dist/init.js';

const own = { version: '1.9.0', peerDependencies: { react: '19.3.1', 'react-dom': '19.3.1', 'react-server-dom-webpack': '19.3.1' } };
const lock = (crates) => Object.entries(crates).map(([name, version]) => `[[package]]\nname = "${name}"\nversion = "${version}"\n`).join('\n');

function app(t) {
  const root = mkdtempSync(join(tmpdir(), 'doctor-'));
  t.after(() => rmSync(root, { recursive: true }));
  cpSync(fileURLToPath(new URL('starter', import.meta.url)), root, { recursive: true });
  init(root, own.version);
  const write = (file, text) => {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), text);
  };
  write('Cargo.lock', lock({ 'inertia-rsc': '1.9.0', 'inertia-rsc-build': '1.9.0', 'laravel-rust': '0.7.3' }));
  for (const name of Object.keys(own.peerDependencies)) write(`node_modules/${name}/package.json`, '{"version":"19.3.1"}');
  write('.env', 'INERTIA_SSR=true\n');
  const problems = () => examine(root, own).filter(({ state }) => state !== 'fine').map(({ state, text }) => `${state}: ${text}`);
  const change = (file, from, to) => write(file, readFileSync(join(root, file), 'utf8').replace(from, to));
  return { root, own, write, change, problems };
}

/** The one thing that is found. */
function only(problems, pattern) {
  assert.equal(problems.length, 1, problems.join('\n'));
  assert.match(problems[0], pattern);
}

test('an app that `init` has set up has nothing wrong', (t) => {
  const { problems } = app(t);
  assert.deepEqual(problems().filter((text) => !text.includes('client-props.json')), []);
});

for (const [name, spoil, pattern] of [
  ['another version of the crates', ({ write }) => write('Cargo.lock', lock({ 'inertia-rsc': '1.8.0', 'inertia-rsc-build': '1.9.0', 'laravel-rust': '0.7.0' })), /wrong: The npm package is 1\.9\.0, but Cargo\.lock has inertia-rsc 1\.8\.0\./],
  ['another version of Laravel', ({ write }) => write('Cargo.lock', lock({ 'inertia-rsc': '1.9.0', 'inertia-rsc-build': '1.9.0', 'laravel-rust': '0.8.0' })), /wrong: This version needs laravel-rust 0\.7, and Cargo\.lock has 0\.8\.0/],
  ['two versions of React', ({ write }) => write('node_modules/react-dom/package.json', '{"version":"19.3.0"}'), /react-dom is 19\.3\.0, not 19\.3\.1/],
  ['the compiler is not called', ({ write }) => write('build.rs', '// inertia_rsc_build::Compiler::new("a").run_or_exit();\nfn main() {}'), /build\.rs does not compile/],
  ['the middleware is only in a comment', ({ change }) => change('src/app.rs', 'inertia_rsc::install!', '// inertia_rsc::install!'), /middleware is not installed/],
  ["Inertia's middleware twice", ({ change }) => change('src/app.rs', 'web.append(example_middleware)', 'web.append(inertia::middleware(H))'), /src\/app\.rs adds `inertia::middleware`/],
  ['another client folder in Vite', ({ change }) => change('vite.config.ts', 'inertiaRsc({', "inertiaRsc({ clientDir: 'resources/js/other',"), /usual one in build\.rs, and resources\/js\/other in vite\.config\.ts/],
  ['app.tsx', ({ change }) => change('resources/js/app.tsx', /mountWithServerContent/g, 'mine'), /app\.tsx does not start the app/],
  ['ssr.tsx', ({ write }) => write('resources/js/ssr.tsx', 'createServer(render);'), /ssr\.tsx does not use `renderPages`/],
  ['server rendering is off', ({ write }) => write('.env', 'INERTIA_SSR=false\n'), /note: INERTIA_SSR is not on/],
  ['no scripts for Node', ({ write }) => write('public/build/manifest.json', '{}'), /note: The scripts for the browser are built, and those for Node are not/],
]) {
  test(`it finds: ${name}`, (t) => {
    const made = app(t);
    spoil(made);
    only(made.problems().filter((text) => !text.includes('client-props.json')), pattern);
  });
}

for (const [name, make] of [
  ["Inertia's middleware by itself, and `install!` without it", ({ change }) => change('src/app.rs', 'inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);', 'inertia_rsc::install!(middleware);\n            middleware.web(|web| web.append(inertia::middleware(HandleInertiaRequests)));')],
  ["Inertia's middleware in a test", ({ write }) => write('src/tests.rs', 'fn app() { web.append(inertia::middleware(H)) }')],
  ['the usual client folder, written on one side', ({ change }) => change('vite.config.ts', 'inertiaRsc({', "inertiaRsc({ clientDir: './resources/js/components/',")],
  ['a Cargo.lock from Windows', ({ write }) => write('Cargo.lock', lock({ 'inertia-rsc': '1.9.0', 'inertia-rsc-build': '1.9.0', 'laravel-rust': '0.7.0' }).replaceAll('\n', '\r\n'))],
  ['a folder with the name of a file', ({ write }) => write('src/odd.rs/readme.txt', '')],
]) {
  test(`it accepts: ${name}`, (t) => {
    const made = app(t);
    make(made);
    assert.deepEqual(made.problems().filter((text) => !text.includes('client-props.json')), []);
  });
}

test('packages of a workspace are in the folder above', (t) => {
  const { root, own: mine } = app(t);
  const shop = join(root, 'apps/shop');
  mkdirSync(shop, { recursive: true });
  assert.ok(!examine(shop, mine).some(({ text }) => text.startsWith('React must be')));
});

test('the way to repair the props names the client folder', (t) => {
  const { change, write, root } = app(t);
  change('build.rs', 'Compiler::new("resources/rsx")', 'Compiler::new("resources/rsx").client_dir("resources/js/client")');
  change('vite.config.ts', 'inertiaRsc({', "inertiaRsc({ clientDir: 'resources/js/client',");
  write('resources/js/client/Card.tsx', 'export default function Card() { return null; }');
  const fixes = examine(root, own).map(({ fix }) => fix);
  assert.ok(fixes.includes('npx inertia-rsc props --client-dir resources/js/client'), fixes.join('\n'));
});

test('the first of two settings counts, as in Laravel', (t) => {
  const { write, problems } = app(t);
  write('.env', 'INERTIA_SSR=false\nINERTIA_SSR=true\n');
  const found = problems().join('\n');
  assert.match(found, /2 times\. The first one counts: false/);
  assert.match(found, /INERTIA_SSR is not on/);
  assert.equal(setting('A="b c" # d', 'A').value, 'b c');
});

test('a page of the running app', () => {
  const page = '<script data-page="app" type="application/json">{"props":{"content":{"$rsc":2}}}</script>';
  const states = (status, html) => examinePage('/a', status, html).map(({ state }) => state);
  assert.deepEqual(states(200, `${page}<div data-server-rendered="true" id="app">`), ['fine']);
  assert.deepEqual(states(200, `${page}<div id="app">`), ['wrong']);
  assert.deepEqual(states(200, '<p>'), ['wrong']);
  assert.deepEqual(states(404, page), ['wrong']);
});
