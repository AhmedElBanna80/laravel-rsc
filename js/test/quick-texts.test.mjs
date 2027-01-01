// A text that changes while the running app is from before. In Rust: crates/inertia-rsc/tests/quick_texts.rs.
import assert from 'node:assert/strict';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

import { buildScriptIn, QuickTexts } from '../dist/quick-texts.js';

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
const PROGRAM = '#!/bin/sh\nmkdir -p "$OUT_DIR/rsx" && cp next.json "$OUT_DIR/rsx/texts.json"\n';

test('only changed texts are given, and only when nothing else has changed', { skip: process.platform === 'win32' && 'the stand-in for the build script is a script' }, async (t) => {
  const root = mkdtempSync(join(tmpdir(), 'quick-texts-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const save = (texts) => writeFileSync(join(root, 'next.json'), JSON.stringify(texts));
  const program = join(root, 'build');
  writeFileSync(program, PROGRAM);
  chmodSync(program, 0o755);
  mkdirSync(join(root, 'out/rsx'), { recursive: true });
  writeFileSync(join(root, 'out/rsx/texts.json'), JSON.stringify({ 'pages 1': ['a', 'b'], 'other 1': ['c'] }));
  const texts = new QuickTexts(root);
  const given = () => JSON.parse(readFileSync(texts.file, 'utf8'));

  save({ 'pages 1': ['a', 'new'], 'other 1': ['c'] });
  assert.equal(await texts.give(), false, 'nothing was built yet');
  const built = () => texts.hasBuilt(script(root, 'app', program).join('\n'));
  built();
  texts.starts();
  assert.equal(await texts.give(), false, 'without cargo it makes something else');
  save({ 'pages 1': ['a', 'b'], 'other 1': ['c'] });
  built();
  save({ 'pages 1': ['a', 'new'], 'other 1': ['c'] });
  texts.starts();
  assert.equal(await texts.give(), true);
  assert.deepEqual(given(), { 'pages 1': { 1: 'new' } });
  save({ 'pages 2': ['a', 'newer'], 'other 1': ['c'] });
  assert.equal(await texts.give(), false, 'the code around the texts is another one');
  save({ 'pages 1': ['a', 'newer'] });
  assert.equal(await texts.give(), false, 'a file is gone');
  assert.deepEqual(given(), { 'pages 1': { 1: 'new' } }, 'the app keeps what it has');
  save({ 'pages 1': ['a', 'b'], 'other 1': ['c'] });
  assert.equal(await texts.give(), true);
  assert.deepEqual(given(), {}, 'as it was built');
  rmSync(join(root, 'next.json'));
  assert.equal(await texts.give(), false, 'the file has a mistake');
  texts.starts();
  assert.equal(existsSync(texts.file), false, 'a new app has its own');

  // One that needs long is tried once.
  writeFileSync(program, '#!/bin/sh\necho x >> tries\nexec sleep 5\n');
  built();
  built();
  assert.equal(await texts.give(), false);
  assert.equal(readFileSync(join(root, 'tries'), 'utf8'), 'x\n');
  texts.end();
});
