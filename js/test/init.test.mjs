// `npx inertia-rsc init`. `starter` holds files of Laravel's own starter app (0.7.0, MIT).
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { LARAVEL, agentsMd, appTsx, buildRs, cargoToml, devScript, env, init, middleware, ssrTsx, viteConfig } from '../dist/init.js';

const COMPONENTS = 'resources/js/components';

function app(t) {
  const root = mkdtempSync(join(tmpdir(), 'init-'));
  t.after(() => rmSync(root, { recursive: true }));
  cpSync(fileURLToPath(new URL('starter', import.meta.url)), root, { recursive: true });
  return { root, read: (file) => readFileSync(join(root, file), 'utf8') };
}

test("Laravel's starter app is set up without anything left to do", (t) => {
  const { root, read } = app(t);
  const { changed, left } = init(root, '1.9.0');
  assert.deepEqual(left, []);
  assert.deepEqual(changed.sort(), ['.agents/skills/server-components/SKILL.md', '.env.example', 'AGENTS.md', 'Cargo.toml', 'build.rs', 'package.json', 'resources/js/app.tsx', 'resources/js/ssr.tsx', 'src/app.rs', 'vite.config.ts']);

  assert.match(read('Cargo.toml'), /\[dependencies\]\ninertia-rsc = "=1\.9\.0"\n/);
  assert.match(read('Cargo.toml'), /tracing = "0\.1"\n\n\[build-dependencies\]\ninertia-rsc-build = "=1\.9\.0"\n\n# Line tables/);
  assert.match(read('build.rs'), /fn main\(\) \{\n {4}inertia_rsc_build::Compiler::new\("resources\/rsx"\)\.run_or_exit\(\);\n/);
  assert.ok(
    read('src/app.rs').includes(`        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(example_middleware);
            });
            inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
        })
`),
    read('src/app.rs'),
  );
  assert.match(read('src/app.rs'), /^use laravel::\{Application, model\};$/m);
  assert.ok(read('vite.config.ts').includes("        inertia(),\n        inertiaRsc({ serve: 'cargo run -- serve' }),\n        react(),"));
  assert.match(read('vite.config.ts'), /'resources\/views\/\*\*', 'resources\/js\/client-props\.json', 'resources\/js\/server\/\*\*'\]/);
  assert.match(read('resources/js/app.tsx'), /createInertiaApp\(\{\n {4}setup: mountWithServerContent,\n {4}serverHead: true,/);
  assert.match(read('resources/js/ssr.tsx'), /serverHead: true/);
  assert.match(read('.env.example'), /^APP_NAME=Laravel\nINERTIA_SSR=true\nLOG_LEVEL=info\n$/);
  assert.equal(
    JSON.parse(read('package.json')).scripts.dev,
    'concurrently --kill-others --names queue,vite --prefix-colors green,magenta "npm run dev:queue" "npm run dev:vite"',
  );
});

test('coding agents get a guide, where the app has such guides', (t) => {
  const { root, read } = app(t);
  init(root, '1.9.0');
  assert.match(read('AGENTS.md'), /^- `upgrading-laravel-rust` .*\n- `server-components` .*\n$/m);
  const skill = read('.agents/skills/server-components/SKILL.md');
  assert.match(skill, /^---\nname: server-components\ndescription: .+\n---\n/);
  // What it names is in the package.
  const own = new URL('../../', import.meta.url);
  const { files } = JSON.parse(readFileSync(new URL('package.json', own), 'utf8'));
  const named = [...skill.matchAll(/`node_modules\/inertia-rsc\/([^`]+)`/g)].map(([, file]) => file);
  assert.equal(named.length, 2);
  for (const file of named) {
    readFileSync(new URL(file, own));
    assert.ok(file === 'README.md' || files.some((folder) => file.startsWith(`${folder}/`)), file);
  }
});

test('an app without guides for agents gets none, and a changed one stays', (t) => {
  const without = app(t);
  rmSync(join(without.root, '.agents'), { recursive: true });
  const { changed, left } = init(without.root, '1.9.0');
  assert.deepEqual([changed.filter((file) => /agents/i.test(file)), left], [[], []]);

  const changedOne = app(t);
  mkdirSync(join(changedOne.root, '.agents/skills/server-components'), { recursive: true });
  writeFileSync(join(changedOne.root, '.agents/skills/server-components/SKILL.md'), 'Mine.');
  init(changedOne.root, '1.9.0');
  assert.equal(changedOne.read('.agents/skills/server-components/SKILL.md'), 'Mine.');
});

test('AGENTS.md: a list of another kind is not touched', () => {
  assert.equal(agentsMd('# App\n\n- `cargo` builds it\n'), undefined);
  assert.match(agentsMd('## Skills\n\n- `a` — A.\n\n## More\n\n- `b` is not one\n'), /- `a` — A\.\n- `server-components` .*\n\n## More/);
});

test('a second run changes nothing', (t) => {
  const { root } = app(t);
  init(root, '1.9.0');
  assert.deepEqual(init(root, '1.9.0'), { changed: [], left: [] });
});

test('help is not an error, and a wrong option is explained without a stack', () => {
  const run = (...args) => spawnSync(process.execPath, [fileURLToPath(new URL('../dist/props/cli.js', import.meta.url)), ...args], { encoding: 'utf8' });
  for (const help of [run('--help'), run('help')]) {
    assert.equal(help.status, 0);
    assert.match(help.stdout, /make page Venue \[--path \/venue\]/);
  }
  const wrong = run('init', '--nonsense');
  assert.equal(wrong.status, 1);
  assert.match(wrong.stderr, /--nonsense[^]*Usage/);
  assert.doesNotMatch(wrong.stderr, /\n\s+at /);
});

test('a folder without a Laravel Rust app is not touched', (t) => {
  const { root, read } = app(t);
  writeFileSync(join(root, 'Cargo.toml'), '[package]\nname = "other"\n');
  assert.throws(() => init(root, '1.9.0'), /no Cargo\.toml with laravel-rust/);
  assert.doesNotMatch(read('build.rs'), /inertia/);
});

test('an app of another version of Laravel Rust is not touched', (t) => {
  const { root, read } = app(t);
  writeFileSync(join(root, 'Cargo.toml'), read('Cargo.toml').replace('version = "0.7"', 'version = "0.2"'));
  assert.throws(() => init(root, '1.9.0'), /needs laravel-rust 0\.7, and Cargo\.toml asks for 0\.2/);
  assert.doesNotMatch(read('build.rs'), /inertia/);
  const own = readFileSync(new URL('../../Cargo.toml', import.meta.url), 'utf8');
  assert.equal(/^laravel-rust = "([\d.]+)"/m.exec(own)[1], LARAVEL);
});

test('files that are no client components keep their folder', (t) => {
  const { root, read } = app(t);
  mkdirSync(join(root, COMPONENTS));
  writeFileSync(join(root, COMPONENTS, 'Button.tsx'), 'export function Button() { return null; }\n');
  init(root, '1.9.0');
  assert.match(read('build.rs'), /\.client_dir\("resources\/js\/client"\)/);
  assert.match(read('vite.config.ts'), /inertiaRsc\(\{ clientDir: 'resources\/js\/client', serve/);
});

test('what is not recognized is left to the developer, and the file as it is', (t) => {
  const { root, read } = app(t);
  const own = "import { createInertiaApp } from '@inertiajs/react';\ncreateInertiaApp({ title: (t) => t, setup({ el, App, props }) { go(el); } });\n";
  writeFileSync(join(root, 'resources/js/app.tsx'), own);
  writeFileSync(join(root, 'src/app.rs'), 'fn configure() { group(inertia::middleware(H)) }\n');
  const { left } = init(root, '1.9.0');
  assert.equal(read('resources/js/app.tsx'), own);
  assert.match(left.join('\n'), /src\/app\.rs: in `with_middleware`/);
  assert.match(left.join('\n'), /app\.tsx: give createInertiaApp `setup/);
  assert.match(left.join('\n'), /ssr\.tsx: .*`title`/);
});

test('middleware: Inertia alone, last, and with a value', () => {
  const chain = (body) => middleware(`x()\n    .with_middleware(|m, _| {\n        ${body}\n    })\n    .run()\n`);
  const install = 'inertia_rsc::install!(m, inertia = H);';
  assert.equal(chain('m.web(|web| {\n            web.append(inertia::middleware(H));\n        });'), `x()\n    .with_middleware(|m, _| {\n        ${install}\n    })\n    .run()\n`);
  assert.match(chain('m.web(|web| {\n            web.append(a).append(inertia::middleware(H));\n        });'), /web\.append\(a\);\n {8}\}\);\n {8}inertia_rsc::install!\(m, inertia = H\);/);
  assert.match(chain('m.web(|web| { web.append(inertia::middleware(H::new("a)", 1))); });'), /inertia = H::new\("a\)", 1\)\);/);
  assert.equal(middleware('.with_middleware(|m, _| { m.web(|w| { w.append(a); }); })'), undefined);
});

test('the import of inertia stays while it is used', () => {
  const text = 'use laravel::{Application, inertia};\nfn a() { inertia::render("A", props! {}) }\n.with_middleware(|m, _| {\n    m.web(|web| { web.append(inertia::middleware(H)); });\n})\n';
  assert.match(middleware(text), /^use laravel::\{Application, inertia\};/);
});

test('other forms of the files', () => {
  assert.equal(buildRs(COMPONENTS)(''), 'fn main() {\n    inertia_rsc_build::Compiler::new("resources/rsx").run_or_exit();\n}\n');
  assert.equal(buildRs(COMPONENTS)('include!("x.rs");'), undefined);
  assert.match(cargoToml('1.9.0')('[dependencies]\na = "1"\n'), /^\[dependencies\]\ninertia-rsc = "=1\.9\.0"\na = "1"\n\n\[build-dependencies\]\ninertia-rsc-build = "=1\.9\.0"\n$/);
  assert.match(cargoToml('1.9.0')('[dependencies]\na = "1"\n[build-dependencies]\ncc = "1"\n'), /\[build-dependencies\]\ninertia-rsc-build = "=1\.9\.0"\ncc = "1"\n$/);
  const patched = '[dependencies]\na = "1"\n\n[patch.crates-io]\ninertia-rsc = { path = "x" }\n';
  assert.match(cargoToml('1.9.0')(patched), /^\[dependencies\]\ninertia-rsc = "=1\.9\.0"\na = "1"\n\n\[build-dependencies\]\ninertia-rsc-build = "=1\.9\.0"\n\n\[patch/);
  assert.equal(viteConfig(COMPONENTS)('export default {};'), undefined);
  assert.match(viteConfig(COMPONENTS)("import inertia from '@inertiajs/vite';\nexport default { plugins: [inertia({ ssr: 'a)' }), react()] };"), /inertia\(\{ ssr: 'a\)' \}\), inertiaRsc\(.*\), react\(\)/);
  assert.match(appTsx("import { createInertiaApp } from '@inertiajs/react';\n\ncreateInertiaApp();\n"), /'inertia-rsc';\n\ncreateInertiaApp\(\{\n {2}setup: mountWithServerContent,\n\}\);/);
  assert.equal(env('A=1'), 'A=1\nINERTIA_SSR=true\n');
  assert.equal(devScript('vite'), 'vite');
  assert.equal(devScript('cargo run & vite'), undefined);
  assert.doesNotMatch(ssrTsx('createInertiaApp({})', 'jsx').text, /ResolvedComponent|!/);
});
