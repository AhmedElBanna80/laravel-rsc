// How the language server treats its rust-analyzer, with one that only writes down what it hears.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test, { after } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { listen, write } from '../dist/messages.js';

const root = realpathSync(mkdtempSync(join(tmpdir(), 'analyzer-process-')));
after(() => rmSync(root, { recursive: true, force: true }));
for (const folder of ['src', 'resources/rsx']) mkdirSync(join(root, folder), { recursive: true });
writeFileSync(join(root, 'Cargo.toml'), '');
writeFileSync(join(root, 'src/main.rs'), 'rsx_mod!(page); rsx_mod!(new);\n');
const page = join(root, 'resources/rsx/page.rsx');
writeFileSync(page, 'fn a() {}\n');
const heard = join(root, 'heard');
const fake = join(root, 'fake.mjs');
const messages = new URL('../dist/messages.js', import.meta.url).href;
writeFileSync(
  fake,
  `#!${process.execPath}
import { spawn } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import { listen, write } from '${messages}';
const note = (what) => appendFileSync(${JSON.stringify(heard)}, JSON.stringify(what) + '\\n');
note({ build: spawn('sleep', ['300'], { stdio: 'ignore' }).pid });
listen(process.stdin, ({ id, method, params }) => {
  note({ method, params });
  if (method === 'initialize') {
    write(process.stdout, { id, result: {} });
    write(process.stdout, { method: 'experimental/serverStatus', params: { quiescent: true } });
  }
  if (JSON.stringify(params).includes('stop_now')) process.exit(1);
});
`,
);
chmodSync(fake, 0o755);

/** Only whole lines: the file is there a moment before the first one is in it. */
const notes = () => (existsSync(heard) ? readFileSync(heard, 'utf8').split('\n').slice(0, -1).map((line) => JSON.parse(line)) : []);
const until = async (what, found) => {
  for (let tries = 0; tries < 200; tries++) {
    const result = found();
    if (result) return result;
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  assert.fail(what);
};
const runs = (pid) => {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
};

test('a new file, one that stops, bad notices, and the end', { skip: process.platform === 'win32' && 'the fake one is a script' }, async () => {
  const server = spawn(process.execPath, [fileURLToPath(new URL('../dist/props/cli.js', import.meta.url)), 'lsp'], { stdio: ['pipe', 'pipe', 'inherit'] });
  after(() => server.kill());
  const told = [];
  listen(server.stdout, (message) => told.push(message));
  const uri = pathToFileURL(page).href;
  const tell = (method, params) => write(server.stdin, { method, params });
  const type = (text) => tell('textDocument/didChange', { textDocument: { uri }, contentChanges: [{ text }] });
  write(server.stdin, { id: 1, method: 'initialize', params: { capabilities: {}, initializationOptions: { build: 'true', rustAnalyzer: fake } } });
  tell('textDocument/didOpen', { textDocument: { uri, text: 'fn a() {}\n' } });

  // Notices that make no sense do not end it.
  tell('textDocument/didChange', { textDocument: { uri }, contentChanges: [] });
  tell('workspace/didChangeWatchedFiles', {});
  await until('told of the bad notice', () => told.find(({ method, params }) => method === 'window/logMessage' && /didChangeWatchedFiles/.test(params.message)));

  type('fn b() {}\n');
  const main = () => notes().filter(({ params }) => params?.textDocument?.uri?.endsWith('main.rs')).map(({ params }) => params.textDocument.text ?? params.contentChanges[0].text);
  await until('the module', () => main().length === 1);
  assert.match(main()[0], /mod page;.*rsx_mod!\(new\)/);
  const added = join(root, 'resources/rsx/new.rsx');
  writeFileSync(added, 'fn c() {}\n');
  tell('workspace/didChangeWatchedFiles', { changes: [{ uri: pathToFileURL(added).href, type: 1 }] });
  await until('the module of the new file', () => /mod new;/.test(main().at(-1)));

  const builds = () => notes().flatMap(({ build }) => build ?? []);
  type('stop_now');
  await until('told that it stopped', () => told.find(({ params }) => /starts again/.test(params?.message)));
  type('fn d() {}\n');
  const second = await until('another one', () => builds()[1]);
  assert.ok(runs(second));
  server.stdin.end();
  await until('what it had started is stopped too', () => !runs(second));
  if (runs(builds()[0])) process.kill(builds()[0]); // Its parent ended by itself.
});
