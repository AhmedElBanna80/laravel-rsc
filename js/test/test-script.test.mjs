// scripts/test.sh with commands that do nothing: when does it record that everything has passed?
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const SCRIPT = fileURLToPath(new URL('../../scripts/test.sh', import.meta.url));
const APPS = ['venues', 'movies', 'gallery', 'docs', 'teams'].map((app) => `examples/${app}/run.sh`);
const INSTALLS = ['starter', 'fresh-app', 'readme', 'registry'].map((app) => `tests/${app}/run.sh`);

// Runs it in a repository of its own. `commands` replaces some that do nothing, or a file of the repository.
function run(t, args, commands = {}, prepare = () => {}) {
  const at = mkdtempSync(join(tmpdir(), 'test-script-'));
  t.after(() => rmSync(at, { recursive: true, force: true }));
  const repository = join(at, 'repository');
  const bin = join(at, 'bin');
  const executable = (path, body) => {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, `#!/bin/sh\n${body}\n`);
    chmodSync(path, 0o755);
  };
  const all = {
    cargo: '',
    npm: '',
    node: '',
    nc: 'exit 1',
    df: 'echo; echo "disk 0 0 99999999 0% /"',
    ...Object.fromEntries([...APPS, ...INSTALLS].map((path) => [path, `echo "$0 $MODE $BROWSER" >> ${at}/ran`])),
    ...commands,
  };
  // The body of a status goes to a file, as GitHub would get it.
  all.gh = `case "$*" in *statuses*) echo "$*" >> ${at}/recorded ;; *) ${commands.gh ?? ':'} ;; esac`;
  for (const [name, body] of Object.entries(all)) executable(join(name.includes('/') ? repository : bin, name), body);
  mkdirSync(join(repository, 'scripts'));
  cpSync(SCRIPT, join(repository, 'scripts/test.sh'));
  mkdirSync(join(repository, 'editors/vscode'), { recursive: true });
  writeFileSync(join(repository, 'editors/vscode/package.json'), '{}');
  writeFileSync(join(repository, '.gitignore'), 'target\n');
  const env = { ...process.env, PATH: `${bin}:${process.env.PATH}`, MODE: 'development', BROWSER: 'firefox' };
  // Of a commit hook that runs these tests.
  for (const name of Object.keys(env)) if (name.startsWith('GIT_')) delete env[name];
  const git = (...words) =>
    execFileSync('git', ['-c', 'user.name=a', '-c', 'user.email=a@example.com', '-c', 'commit.gpgsign=false', ...words], { cwd: repository, env });
  git('init', '-q');
  git('add', '-A');
  git('commit', '-qm', 'all');
  prepare(repository);
  const { status, stdout } = spawnSync('sh', ['scripts/test.sh', ...args], { cwd: repository, env, encoding: 'utf8' });
  const read = (name) => { try { return readFileSync(join(at, name), 'utf8'); } catch { return ''; } };
  return { status, stdout, recorded: read('recorded'), ran: read('ran').trim().split('\n'), read, head: String(git('rev-parse', 'HEAD')).trim() };
}

test('records success for the commit, when all have passed', (t) => {
  const { status, stdout, recorded, ran, head } = run(t, ['post']);
  assert.equal(status, 0, stdout);
  assert.match(recorded, new RegExp(`statuses/${head} .*state=success`));
  assert.match(recorded, /quick/);
  assert.match(stdout, /passed editor-vscode-install .*\npassed editor-vscode \d/);
  assert.equal(ran.length, 6);
  assert.ok(ran.slice(0, 5).every((line) => line.endsWith('production chromium')), 'not what the shell had set');
});

test('`full` runs each app in both modes and in three browsers', (t) => {
  const { status, ran } = run(t, ['full']);
  assert.equal(status, 0);
  for (const app of APPS) {
    const with_ = ran.filter((line) => line.startsWith(app)).map((line) => line.slice(app.length + 1));
    assert.deepEqual(with_.sort(), ['development chromium', 'production chromium', 'production firefox', 'production webkit']);
  }
  for (const app of INSTALLS) assert.equal(ran.filter((line) => line.startsWith(app)).length, 1);
});

test('records a failure', (t) => {
  for (const commands of [
    { cargo: '[ "$1" != clippy ]' },
    { npm: '[ "$1" != test ]' }, // In the background.
    { npm: '[ "$1" != test ] || kill $PPID' }, // It leaves no result.
    { 'examples/teams/run.sh': 'exit 1' },
    // A port is in use when the first app should start, and that cannot be written down.
    { nc: 'echo >> ../asked; [ $(wc -l < ../asked) -le 101 ] || exit 1; touch target/tests/stopped; chmod a-w target/tests/stopped', sleep: '' },
  ]) {
    const { status, recorded } = run(t, ['post'], commands);
    assert.equal(status, 1, JSON.stringify(commands));
    assert.match(recorded, /state=failure/, JSON.stringify(commands));
  }
});

test('records nothing when it says nothing about the commit', (t) => {
  for (const [why, commands, prepare] of [
    ['full disk', { df: 'echo; echo "disk 0 0 1000 0% /"' }],
    ['a file changed for a while', { 'examples/venues/run.sh': 'echo >> .gitignore', 'examples/movies/run.sh': 'git checkout -q .gitignore' }],
    ['another commit for a while', { 'examples/venues/run.sh': 'git checkout -q -b other && git checkout -q -' }],
    ['changes before', {}, (repository) => writeFileSync(join(repository, 'new'), '')],
    ['not pushed', { gh: 'exit 1' }],
    ['another run', {}, (repository) => mkdirSync(join(repository, 'target/tests.lock'), { recursive: true })],
    ['nothing installed', { npm: '[ "$3" != ci ]' }],
  ]) {
    const { status, recorded } = run(t, ['post'], commands, prepare);
    assert.notEqual(status, 0, why);
    assert.equal(recorded, '', why);
  }
});

test('when it is stopped, the tests in the background stop too', async (t) => {
  // As npm does: it stops its shell at once, and what that one has started goes on alone.
  const npm = `[ "$1" = test ] || exit 0
trap 'kill $!; exit' TERM
sh -c '{ sleep 2; echo late >> ../late; } & wait' &
wait`;
  const { status, stdout, read } = run(t, ['post'], { npm, cargo: '[ "$1" != clippy ] || { sleep .5; kill -TERM $PPID; }' });
  assert.equal(status, 130);
  await sleep(2500);
  assert.equal(read('late'), '');
  assert.doesNotMatch(stdout, /npm/);
});
