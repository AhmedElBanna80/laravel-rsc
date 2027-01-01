// Markup that changes while the running app is from before. In Rust: crates/inertia-rsc-build/tests/fixture/tests/quick_markup.rs.
import assert from 'node:assert/strict';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

import { buildScriptIn, QuickMarkup } from '../dist/quick-markup.js';

const script = (root, id, program) => [
  JSON.stringify({ reason: 'compiler-artifact', package_id: id, manifest_path: join(root, 'Cargo.toml'), target: { kind: ['custom-build'] }, filenames: [program] }),
  JSON.stringify({ reason: 'build-script-executed', package_id: id, out_dir: join(root, 'out') }),
];

test('the build script of the app itself is found among the others', () => {
  const messages = [...script('/other', 'other', '/other/build'), 'warning: text', ...script('/app', 'app', '/app/build')].join('\n');
  assert.deepEqual(buildScriptIn(messages, '/app'), { program: '/app/build', out: join('/app', 'out') });
  assert.equal(buildScriptIn(messages, '/third'), undefined);
});

// The stand-in for the compiled `build.rs` gives what the test has written to `next.json`, or fails without it.
const PROGRAM = '#!/bin/sh\nmkdir -p "$OUT_DIR/rsx" && cp next.json "$OUT_DIR/rsx/markup.json"\n';

test('only changed templates are given, and only when nothing else has changed', { skip: process.platform === 'win32' && 'the stand-in for the build script is a script' }, async (t) => {
  const root = mkdtempSync(join(tmpdir(), 'quick-markup-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const save = (markup) => writeFileSync(join(root, 'next.json'), JSON.stringify(markup));
  const program = join(root, 'build');
  writeFileSync(program, PROGRAM);
  chmodSync(program, 0o755);
  mkdirSync(join(root, 'out/rsx'), { recursive: true });
  writeFileSync(join(root, 'out/rsx/markup.json'), JSON.stringify({ 'pages 1': ['a', 'b'], 'other 1': ['c'] }));
  const said = [];
  const markup = new QuickMarkup(root, (line) => said.push(line));
  const given = () => JSON.parse(readFileSync(markup.file, 'utf8'));

  save({ 'pages 1': ['a', 'new'], 'other 1': ['c'] });
  assert.equal(await markup.give(), false, 'nothing was built yet');
  const built = () => markup.hasBuilt(script(root, 'app', program).join('\n'));
  built();
  markup.starts();
  assert.equal(await markup.give(), false, 'without cargo it makes something else');
  save({ 'pages 1': ['a', 'b'], 'other 1': ['c'] });
  built();
  save({ 'pages 1': ['a', 'new'], 'other 1': ['c'] });
  markup.starts();
  assert.equal(await markup.give(), true);
  assert.deepEqual(given(), { 'pages 1': { 1: 'new' } });
  save({ 'pages 2': ['a', 'newer'], 'other 1': ['c'] });
  assert.equal(await markup.give(), false, 'the code around the markup is another one');
  save({ 'pages 1': ['a', 'newer'] });
  assert.equal(await markup.give(), false, 'a file is gone');
  assert.deepEqual(given(), { 'pages 1': { 1: 'new' } }, 'the app keeps what it has');
  save({ 'pages 1': ['a', 'b'], 'other 1': ['c'] });
  assert.equal(await markup.give(), true);
  assert.deepEqual(given(), {}, 'as it was built');
  rmSync(join(root, 'next.json'));
  assert.equal(await markup.give(), false, 'the file has a mistake');
  markup.starts();
  assert.equal(existsSync(markup.file), false, 'a new app has its own');

  // One that needs long is tried twice, and not again after each build.
  writeFileSync(program, '#!/bin/sh\necho x >> tries\nexec sleep 5\n');
  for (let build = 0; build < 5; build++) built();
  assert.equal(await markup.give(), false);
  assert.equal(readFileSync(join(root, 'tries'), 'utf8'), 'x\nx\n');
  assert.equal(said.length, 1, said.join());
  markup.end();
});

test('one that is only slow when a text has changed is given up after the second time', { skip: process.platform === 'win32' && 'the stand-in for the build script is a script' }, async (t) => {
  const root = mkdtempSync(join(tmpdir(), 'quick-markup-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const program = join(root, 'build');
  writeFileSync(program, `#!/bin/sh\nif [ -e changed ]; then echo x >> late; exec sleep 5; fi\n${PROGRAM}`);
  chmodSync(program, 0o755);
  mkdirSync(join(root, 'out/rsx'), { recursive: true });
  for (const file of ['next.json', 'out/rsx/markup.json']) writeFileSync(join(root, file), '{"pages 1":["a"]}');
  const said = [];
  const markup = new QuickMarkup(root, (line) => said.push(line));
  const change = async (isSlow) => {
    markup.hasBuilt(script(root, 'app', program).join('\n'));
    markup.starts();
    if (isSlow) writeFileSync(join(root, 'changed'), '');
    assert.equal(await markup.give(), !isSlow);
    rmSync(join(root, 'changed'), { force: true });
  };
  await change(true);
  await change(false); // A good one: the slow one before it no longer counts.
  for (let time = 0; time < 4; time++) await change(true);
  assert.equal(readFileSync(join(root, 'late'), 'utf8'), 'x\nx\nx\n');
  assert.equal(said.length, 1, said.join());
  rmSync(program);
  markup.hasBuilt(script(root, 'app', program).join('\n'));
  assert.equal(await markup.give(), false, 'the program is gone');
  markup.end();
});

test('a build script that writes into the source does not start builds without end', { skip: process.platform === 'win32' && 'the stand-in for the build script is a script' }, (t) => {
  const root = mkdtempSync(join(tmpdir(), 'quick-markup-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const program = join(root, 'build');
  writeFileSync(program, `${PROGRAM}echo x >> generated.rs\n`);
  chmodSync(program, 0o755);
  mkdirSync(join(root, 'out/rsx'), { recursive: true });
  for (const file of ['next.json', 'out/rsx/markup.json']) writeFileSync(join(root, file), '{"pages 1":["a"]}');
  const markup = new QuickMarkup(root);
  // Each time it writes, Vite sees a change and builds again.
  for (let build = 0; build < 5; build++) markup.hasBuilt(script(root, 'app', program).join('\n'));
  assert.equal(readFileSync(join(root, 'generated.rs'), 'utf8'), 'x\n');
  markup.end();
});
