// The Vite plugin's `serve` with a cargo that builds nothing: which app runs after changes that come together?
import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import test from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';

import { CHANGED, serveRust } from '../dist/rust.js';

const alive = (pid) => {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
};

// `build` is quick, and `run` builds too. The app takes 250 ms to stop, and says which version of the file it was built from.
const CARGO = `#!/bin/sh
sleep .03
if [ "$(cat page.rsx)" = mistake ]; then echo 'error: a mistake' >&2; exit 101; fi
cp page.rsx built
if [ "$1" = build ]; then printf '   Compiling app v1\\nwarning: app@1: page.rsx:1:1: <img> has no alt\\n    Finished in 1s\\n' >&2; echo '{"reason":"compiler-artifact","target":{"kind":["bin"]},"executable":"./app"}'; exit; fi
exec ./app $(cat options)
`;
const APP = `#!/bin/sh
[ "$*" = "$(cat options)" ] || exit 1
echo "$$ $(cat built)" >> apps
trap 'sleep .25; exit' TERM
echo running at
while :; do sleep .02; done
`;

for (const options of ['serve', '']) test(`one app runs, the newest that compiles, whenever the second change comes: cargo run ${options}`, { skip: process.platform === 'win32' && 'the stand-in for cargo is a script' }, async (t) => {
  const path = process.env.PATH;
  t.after(() => (process.env.PATH = path));
  const root = mkdtempSync(join(tmpdir(), 'serve-rust-'));
  for (const [name, text] of [['cargo', CARGO], ['app', APP]]) {
    writeFileSync(join(root, name), text);
    chmodSync(join(root, name), 0o755);
  }
  process.env.PATH = `${root}${delimiter}${path}`;

  const watcher = new EventEmitter();
  const httpServer = new EventEmitter();
  const said = [];
  const mistakes = [];
  const warnings = [];
  let told = 0;
  let last; // What the browser has heard last.
  const save = (text) => {
    writeFileSync(join(root, 'page.rsx'), text);
    watcher.emit('change', join(root, 'page.rsx'));
  };
  const apps = () => readFileSync(join(root, 'apps'), 'utf8').trim().split('\n').map((line) => line.split(' '));
  const running = () => apps().filter(([pid]) => alive(Number(pid))).map(([, version]) => version);
  const settle = async (version) => {
    for (const end = Date.now() + 10_000; Date.now() < end; await sleep(20)) if (String(running()) === version) break;
    await sleep(500); // Is another one started after it?
    assert.deepEqual(running(), [version]);
  };
  writeFileSync(join(root, 'page.rsx'), 'first');
  writeFileSync(join(root, 'apps'), '');
  writeFileSync(join(root, 'options'), options);
  serveRust({ config: { root, logger: { info: (line) => said.push(line), warn: (line) => warnings.push(line), error: (line) => mistakes.push(line) } }, watcher, httpServer, ws: { send: ({ type, event }) => (told += (last = event ?? type) === CHANGED) } }, options ? `cargo run -- ${options}` : 'cargo run', '');
  t.after(async () => {
    httpServer.emit('close');
    for (const [pid] of apps()) if (alive(Number(pid))) process.kill(Number(pid), 'SIGKILL'); // One left over would keep the test from ending.
    rmSync(root, { recursive: true, force: true });
  });
  await settle('first');
  assert.deepEqual(warnings, ['warning: app@1: page.rsx:1:1: <img> has no alt']);
  for (const pause of [0, 50, 100, 125, 150, 175, 200, 250, 350]) {
    const before = told;
    save(`a${pause}`);
    await sleep(pause);
    save(`b${pause}`);
    await settle(`b${pause}`);
    assert.ok(told > before, `the page hears of a change ${pause} ms after another`);
  }
  assert.deepEqual(mistakes, []);
  // The app may be stopping, or `cargo run` may see the mistake first.
  for (const pause of [0, 50, 100, 150, 200, 300, 325, 350, 375, 400, 450]) {
    save(`c${pause}`);
    await sleep(pause);
    const said = mistakes.length;
    save('mistake');
    for (const end = Date.now() + 10_000; Date.now() < end && !(last === 'error' && mistakes.length > said && running().length === 1); ) await sleep(20);
    await sleep(500); // Does it stay so?
    assert.equal(last, 'error', `the page shows the mistake, ${pause} ms after a change`);
    assert.equal(running().length, 1, `an app runs after a mistake ${pause} ms after a change`);
    assert.ok(mistakes.length > said && mistakes.every((line) => line.includes('a mistake')), mistakes.join());
    save(`d${pause}`);
    await settle(`d${pause}`);
  }
  assert.ok(said.some((line) => /building/.test(line)), 'a build says that it has begun');
});
