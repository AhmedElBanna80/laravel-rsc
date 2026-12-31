// With CHOKIDAR_USEPOLLING, Vite compares files. On macOS it would still wait for the system's reports without the plugin's help.
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

import { createServer } from 'vite';

import inertiaRsc from '../dist/vite.js';

test('CHOKIDAR_USEPOLLING is kept, also on macOS', async (t) => {
  const before = process.env.CHOKIDAR_USEPOLLING;
  t.after(() => (before === undefined ? delete process.env.CHOKIDAR_USEPOLLING : (process.env.CHOKIDAR_USEPOLLING = before)));
  const root = mkdtempSync(join(tmpdir(), 'polling-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const watches = async (value, watch) => {
    if (value === undefined) delete process.env.CHOKIDAR_USEPOLLING;
    else process.env.CHOKIDAR_USEPOLLING = value;
    const server = await createServer({ root, configFile: false, logLevel: 'silent', plugins: [inertiaRsc()], server: { middlewareMode: true, ws: false, watch } });
    const { usePolling, useFsEvents } = server.watcher.options;
    await server.close();
    return { usePolling: Boolean(usePolling), useFsEvents: Boolean(useFsEvents) };
  };
  const polls = { usePolling: true, useFsEvents: false };
  assert.deepEqual(await watches('1'), polls);
  assert.deepEqual(await watches('true'), polls);
  for (const off of [undefined, '0', 'false', '']) assert.equal((await watches(off)).usePolling, false, String(off));
  assert.deepEqual(await watches(undefined, { usePolling: true }), polls); // What the app says itself.
});
