// The Vite plugin's `serve` with an app that needs longer to start than Vite waits for it. In a file of its own, because it takes that long.
import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { chmodSync, existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import test from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';

import { CHANGED, serveRust } from '../dist/rust.js';

// The first app is there at once. The next one says so when the test has made the file `go`.
const CARGO = `#!/bin/sh
if [ "$1" = build ]; then exit; fi
if [ -e first ]; then until [ -e go ]; do sleep .02; done; fi
touch first
echo running at
while :; do sleep .02; done
`;

test('the page hears of an app again that was there later', { skip: process.platform === 'win32' && 'the stand-in for cargo is a script' }, async (t) => {
  const path = process.env.PATH;
  const root = mkdtempSync(join(tmpdir(), 'serve-rust-'));
  writeFileSync(join(root, 'cargo'), CARGO);
  chmodSync(join(root, 'cargo'), 0o755);
  process.env.PATH = `${root}${delimiter}${path}`;
  const [watcher, httpServer] = [new EventEmitter(), new EventEmitter()];
  let told = 0;
  const reaches = async (number) => {
    for (const end = Date.now() + 20_000; told < number && Date.now() < end; ) await sleep(20);
    await sleep(200); // Not more than that.
    assert.equal(told, number);
  };
  t.after(() => {
    httpServer.emit('close');
    process.env.PATH = path;
    rmSync(root, { recursive: true, force: true });
  });
  serveRust({ config: { root, logger: { info() {}, error() {} } }, watcher, httpServer, ws: { send: ({ event }) => (told += event === CHANGED) } }, 'cargo run', '');
  for (const end = Date.now() + 10_000; !existsSync(join(root, 'first')) && Date.now() < end; ) await sleep(20);
  await sleep(200);
  assert.equal(told, 0);
  watcher.emit('change', join(root, 'page.rsx'));
  await reaches(1); // An app that says nothing must not keep the page waiting.
  writeFileSync(join(root, 'go'), '');
  await reaches(2);
});
