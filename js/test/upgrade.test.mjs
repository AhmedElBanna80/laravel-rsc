// `npx inertia-rsc@latest upgrade`. `starter` holds files of Laravel's own starter app (0.7.0, MIT).
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { init } from '../dist/init.js';
import { CHANGES, changesBetween, compare, inCargoToml, upgrade } from '../dist/upgrade.js';

const root = fileURLToPath(new URL('../..', import.meta.url));
const own = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
const REACT = own.peerDependencies.react;
const FILES = ['package.json', 'Cargo.toml', '.agents/skills/server-components/SKILL.md', 'AGENTS.md', 'build.rs'];

/** Laravel's starter app with an older version of the library, committed. */
function app(t, version = '1.13.0') {
  const folder = mkdtempSync(join(tmpdir(), 'upgrade-'));
  t.after(() => rmSync(folder, { recursive: true }));
  cpSync(join(root, 'js/test/starter'), folder, { recursive: true });
  init(folder, version);
  const read = (file) => readFileSync(join(folder, file), 'utf8');
  const write = (file, text) => writeFileSync(join(folder, file), text);
  const json = JSON.parse(read('package.json'));
  Object.assign(json.dependencies, { 'inertia-rsc': `^${version}`, react: '19.2.0', 'react-dom': '19.2.0', 'react-server-dom-webpack': '19.2.0' });
  write('package.json', `${JSON.stringify(json, null, 2)}\n`);
  const git = (...args) => assert.equal(spawnSync('git', ['-c', 'user.name=a', '-c', 'user.email=a@example.com', '-c', 'commit.gpgsign=false', ...args], { cwd: folder }).status, 0);
  git('init', '-q');
  git('add', '-A');
  git('commit', '-qm', 'before');
  return { folder, read, write, git, all: () => FILES.map(read) };
}

test('an older app comes to this version, and nothing else changes', (t) => {
  const { folder, read, all } = app(t);
  const before = all();
  const { changed, left, from, byHand } = upgrade(folder, own);
  assert.deepEqual(changed.sort(), ['Cargo.toml', 'package.json']);
  assert.deepEqual([left, from], [[], '1.13.0']);
  assert.deepEqual(byHand, CHANGES.filter(({ version }) => compare(version, '1.13.0') > 0).map(({ version, change }) => `${version}: ${change}`));
  assert.deepEqual(all(), before.map((text) => text.replaceAll('^1.13.0', own.version).replaceAll('1.13.0', own.version).replaceAll('19.2.0', REACT)));
  assert.match(read('Cargo.toml'), new RegExp(`^inertia-rsc = "=${own.version}"$`, 'm'));
  assert.match(read('package.json'), new RegExp(`"inertia-rsc": "${own.version}"`));
  assert.deepEqual(upgrade(folder, own), { changed: [], left: [], from: own.version, byHand: [] }); // Also with these changes uncommitted.
});

test('not over changes that are not committed', (t) => {
  const { folder, read, write, git, all } = app(t);
  write('Cargo.toml', `${read('Cargo.toml')}\n# mine\n`);
  const before = all();
  assert.throws(() => upgrade(folder, own), /Commit or undo your changes in Cargo\.toml first/);
  assert.deepEqual(all(), before);
  git('add', '-A'); // Staged is not committed.
  assert.throws(() => upgrade(folder, own), /Cargo\.toml first/);
  git('commit', '-qm', 'mine');
  write('build.rs', `${read('build.rs')}// Another file does not matter.\n`);
  assert.deepEqual(upgrade(folder, own).changed.sort(), ['Cargo.toml', 'package.json']);
});

test('what it refuses, before it changes anything', (t) => {
  for (const [change, why] of [
    [(one) => one.write('Cargo.toml', one.read('Cargo.toml').replaceAll('=1.13.0', '=99.0.0')), /newer than/],
    [(one) => one.write('Cargo.toml', one.read('Cargo.toml').replace(/^laravel-rust = .*$/m, 'laravel-rust = "0.6"')), /needs laravel-rust 0\.7/],
    [(one) => rmSync(join(one.folder, 'Cargo.toml')), /no Cargo\.toml and package\.json/],
    [(one) => one.write('Cargo.toml', one.read('Cargo.toml').replace(/^inertia-rsc.*\n/gm, '')), /Cargo\.toml does not have inertia-rsc yet/],
    [(one) => one.write('package.json', one.read('package.json').replace('"inertia-rsc"', '"other"')), /package\.json does not have inertia-rsc/],
  ]) {
    const one = app(t);
    change(one);
    const files = () => ['package.json', 'Cargo.toml'].map((file) => existsSync(join(one.folder, file)) && one.read(file));
    const before = files();
    assert.throws(() => upgrade(one.folder, own), why);
    assert.deepEqual(files(), before);
  }
});

test('a version that is not written as one is left to the developer', (t) => {
  const { folder, read, write, git } = app(t);
  write('package.json', read('package.json').replace('"^1.13.0"', '"file:../inertia-rsc.tgz"'));
  write('.agents/skills/server-components/SKILL.md', 'old');
  git('commit', '-qam', 'mine');
  const { changed, left } = upgrade(folder, own);
  assert.deepEqual(changed.sort(), ['Cargo.toml', 'package.json']); // For React.
  assert.equal(left.length, 2);
  assert.match(left[0], /package\.json asks for inertia-rsc with file:\.\.\/inertia-rsc\.tgz/);
  assert.match(left[1], /SKILL\.md, for coding agents, is not that of/);
});

test('the version of a workspace', (t) => {
  const { folder, read, write, git } = app(t);
  const member = join(folder, 'web');
  mkdirSync(member);
  cpSync(join(folder, 'package.json'), join(member, 'package.json'));
  writeFileSync(join(member, 'Cargo.toml'), '[dependencies]\nlaravel-rust = "0.7"\ninertia-rsc.workspace = true\n[build-dependencies]\ninertia-rsc-build = { workspace = true }\n');
  write('Cargo.toml', `[workspace.dependencies]\ninertia-rsc = "=1.13.0"\ninertia-rsc-build = "=1.13.0"\n`);
  git('add', '-A');
  git('commit', '-qm', 'mine');
  const { changed, left } = upgrade(member, own);
  assert.deepEqual([changed.sort(), left], [['../Cargo.toml', 'package.json'], []]);
  assert.equal(read('Cargo.toml'), `[workspace.dependencies]\ninertia-rsc = "=${own.version}"\ninertia-rsc-build = "=${own.version}"\n`);
});

test('an app that is its own workspace, and one on another Laravel', (t) => {
  const { folder, read, write, git } = app(t);
  const shared = '[workspace.dependencies]\nlaravel-rust = "0.7"\ninertia-rsc = "1.13"\ninertia-rsc-build = "=1.13.0"\n';
  const mine = '[dependencies]\nlaravel-rust.workspace = true\ninertia-rsc.workspace = true\n[build-dependencies.inertia-rsc-build]\nworkspace = true\n';
  write('Cargo.toml', shared + mine);
  git('commit', '-qam', 'mine');
  const { left, from } = upgrade(folder, own);
  assert.deepEqual([left, compare(from, '1.13')], [[], 0]);
  assert.equal(read('Cargo.toml'), shared.replace('"1.13"', `"=${own.version}"`).replace('1.13.0', own.version) + mine);
  for (const text of [shared.replace('0.7', '0.6') + mine, mine + shared.replace('0.7', '0.6')]) {
    write('Cargo.toml', text);
    assert.throws(() => upgrade(folder, own), /needs laravel-rust 0\.7/);
    assert.equal(read('Cargo.toml'), text);
  }
});

test('a workspace above that is not that of the app does not count', (t) => {
  const { folder, write } = app(t);
  const other = join(folder, 'other');
  cpSync(folder, join(tmpdir(), `${folder.split('/').at(-1)}-copy`), { recursive: true });
  const copy = join(tmpdir(), `${folder.split('/').at(-1)}-copy`);
  t.after(() => rmSync(copy, { recursive: true }));
  cpSync(copy, other, { recursive: true });
  writeFileSync(join(other, 'Cargo.toml'), readFileSync(join(other, 'Cargo.toml'), 'utf8').replace(/^laravel-rust = .*$/m, 'laravel-rust = { git = "https://a.be" }'));
  write('Cargo.toml', '[workspace.dependencies]\nlaravel-rust = "0.6"\n');
  rmSync(join(other, '.git'), { recursive: true });
  rmSync(join(folder, '.git'), { recursive: true });
  assert.deepEqual(upgrade(other, own).changed.sort(), ['Cargo.toml', 'package.json']);
});

test('the command names what it changed, and the package manager of the repository', (t) => {
  const cli = join(root, 'js/dist/props/cli.js');
  const run = (folder) => {
    const { status, stdout, stderr } = spawnSync(process.execPath, [cli, 'upgrade', '--no-install'], { cwd: folder, encoding: 'utf8' });
    assert.equal(status, 0, stderr);
    return stdout;
  };
  const { folder, write, git } = app(t);
  const member = join(folder, 'web');
  mkdirSync(member);
  for (const file of ['package.json', 'Cargo.toml']) cpSync(join(folder, file), join(member, file));
  write('pnpm-lock.yaml', '');
  git('add', '-A');
  git('commit', '-qm', 'mine');
  const said = run(member);
  assert.match(said, /Changed:\n {2}package\.json\n {2}Cargo\.toml\n/);
  assert.match(said, /install the packages: pnpm install\n/);
  assert.match(said, /from 1\.13\.0 to .*\n {2}- 1\.14\.0: /);
  rmSync(join(folder, '.git'), { recursive: true }); // Then a lock file above can be of something else.
  write('web/package.json', readFileSync(join(member, 'package.json'), 'utf8').replace(own.version, '1.13.0'));
  assert.match(run(member), /install the packages: npm install\n/);
});

test('`init` uses the package manager of the repository too', (t) => {
  const { folder, write } = app(t);
  const member = join(folder, 'web');
  cpSync(join(root, 'js/test/starter'), member, { recursive: true });
  write('bun.lockb', '');
  const { stdout } = spawnSync(process.execPath, [join(root, 'js/dist/props/cli.js'), 'init', '--no-install'], { cwd: member, encoding: 'utf8' });
  assert.match(stdout, /install the packages: bun add --exact react@/);
});

test('without git, and with the line ends of Windows', (t) => {
  const { folder, read, write } = app(t);
  rmSync(join(folder, '.git'), { recursive: true });
  const before = read('Cargo.toml').replaceAll('\n', '\r\n');
  write('Cargo.toml', before);
  upgrade(folder, own);
  assert.equal(read('Cargo.toml'), before.replaceAll('1.13.0', own.version));
});

test('where a version can be in Cargo.toml', () => {
  const text = `[dependencies]
inertia-rsc = { features = ["ai"], version = "=1.2.3" } # "9.9.9"
other = "1.2.3"
# inertia-rsc = "0.0.1"
[build-dependencies.inertia-rsc-build]
version = "1.2.4"
features = []
[target.'cfg(unix)'.dev-dependencies]
inertia-rsc = { path = "../x" } # version = "1.0.0"
[patch.crates-io]
inertia-rsc = { path = "../y", version = "5.0.0" }
`;
  const places = inCargoToml(text, ['inertia-rsc', 'inertia-rsc-build']);
  assert.deepEqual(places.map(({ name, written }) => [name, written]), [['inertia-rsc', '=1.2.3'], ['inertia-rsc-build', '1.2.4'], ['inertia-rsc', '{ path = "../x" } # version = "1.0.0"']]);
  const table = inCargoToml("[dependencies.inertia-rsc]\ngit = \"https://a.be\"\n\n[build-dependencies.inertia-rsc-build]\nversion = '1.2.3'\n[dependencies.inertia-rsc]\nworkspace = true", ['inertia-rsc', 'inertia-rsc-build']);
  assert.deepEqual(table.map(({ written }) => written), ['git = "https://a.be"', '1.2.3', 'workspace = true']);
  const dots = '[dependencies]\ninertia-rsc.workspace = true\ninertia-rsc.features = ["ai"]\n[build-dependencies]\ninertia-rsc-build.version = "1.2.3"\ninertia-rsc-build.default-features = false\n';
  const dotted = inCargoToml(dots, ['inertia-rsc', 'inertia-rsc-build']);
  assert.equal(dotted[1].at, dots.indexOf('1.2.3'));
  assert.deepEqual(dotted.map(({ written }) => written), ['workspace = true', '1.2.3']);
  for (const { at, written } of places.slice(0, 2)) assert.equal(text.slice(at, at + written.length), written);
});

test('the list of changes by hand', () => {
  assert.ok(compare('1.9.0', '1.10.0') < 0 && compare('2.0.0', '1.99.9') > 0 && compare('1.2.3', '1.2.3') === 0);
  assert.deepEqual(CHANGES.map(({ version }) => version), CHANGES.map(({ version }) => version).sort(compare));
  assert.ok(CHANGES.every(({ version }) => /^\d+\.\d+\.\d+$/.test(version) && compare(version, own.version) <= 0));
  assert.equal(changesBetween('1.16.0', '1.21.0').length, 0);
  assert.match(changesBetween('1.10.0', '1.11.0').join(), /inertia_rsc::typescript/);
  assert.match(changesBetween('1.13', '1.15.0').join(), /^1\.14\.0: /);
  assert.match(changesBetween('1.23.0', '1.24.0').join(), /Accepts/);
});
