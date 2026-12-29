// Rust in `.rsx` files, asked of the real rust-analyzer: `rustup component add rust-analyzer rust-src`.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test, { after } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { withViews } from '../dist/analyzer.js';
import { listen, write } from '../dist/messages.js';

const root = realpathSync(mkdtempSync(join(tmpdir(), 'analyzer é ')));
const put = (path, text) => {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
};
const PAGE = `use crate::Film;

pub fn page(films: &[Film]) -> Node {
    <main>
        {films.iter().map(|film| <li key={film.id}>é {film.title}</li>)}
        <Card film={films[0]} />
    </main>
}
`;
const MAIN = `inertia_rsc::rsx_mod!(page); inertia_rsc::rsx_mod!(pub parts::card);
pub struct Film { pub id: u32, pub title: String }
/// Seconds.
pub fn length(film: &Film) -> u32 { film.id }
pub mod deep { pub fn hidden_in_here() {} }
fn main() {}
`;
put('Cargo.toml', '[package]\nname = "app"\nversion = "0.0.0"\nedition = "2024"\n[workspace]\n');
put('rust-toolchain.toml', readFileSync(new URL('../../rust-toolchain.toml', import.meta.url), 'utf8'));
put('src/main.rs', MAIN);
put('resources/rsx/page.rsx', PAGE);
put('resources/rsx/parts/card.rsx', 'pub fn Card() -> Node { <p /> }\n');

after(() => rmSync(root, { recursive: true, force: true }));

test('the modules of markup', () => {
  const file = (name) => JSON.stringify(join(root, 'resources/rsx', name));
  assert.equal(withViews(MAIN, root).split('\n')[0], `#[path = ${file('page.rsx.rs')}] mod page; #[path = ${file('parts/card.rsx.rs')}] pub mod card;`);
  const other = 'rsx_mod!(guide); // Markdown';
  assert.equal(withViews(other, root), other);
  assert.equal(withViews('rsx_mod!(\n  page\n);\nx', root).split('\n').length, 4);
});

function start(rustAnalyzer) {
  const server = spawn(process.execPath, [fileURLToPath(new URL('../dist/props/cli.js', import.meta.url)), 'lsp'], { stdio: ['pipe', 'pipe', 'inherit'] });
  after(() => server.kill());
  const waiting = new Map();
  const told = [];
  listen(server.stdout, (message) => (message.id === undefined ? told.push(message) : waiting.get(message.id)(message)));
  let id = 0;
  const ask = (method, params) => new Promise((resolve) => (waiting.set(++id, resolve), write(server.stdin, { id, method, params })));
  const tell = (method, params) => write(server.stdin, { method, params });
  const uri = pathToFileURL(join(root, 'resources/rsx/page.rsx')).href;
  const ready = ask('initialize', { capabilities: { textDocument: { completion: { completionItem: { snippetSupport: true, resolveSupport: { properties: ['additionalTextEdits', 'documentation'] } } } } }, initializationOptions: { build: 'cargo build --offline', rustAnalyzer } });
  tell('textDocument/didOpen', { textDocument: { uri, text: PAGE } });
  /** What it says at `|` when the page has `to` in the place of `from`. */
  const at = async (method, from, to) => {
    const typed = PAGE.replace(from, () => to);
    const offset = PAGE.indexOf(from) + to.indexOf('|');
    const text = typed.slice(0, offset) + typed.slice(offset + 1);
    tell('textDocument/didChange', { textDocument: { uri }, contentChanges: [{ text }] });
    const before = text.slice(0, offset).split('\n');
    for (let tries = 0; ; tries++) {
      const { result, error } = await ask(method, { textDocument: { uri }, position: { line: before.length - 1, character: before.at(-1).length } });
      assert.equal(error, undefined);
      if (!result?.isIncomplete || result.items.length > 0 || tries > 300) return result;
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  };
  return { server, ask, tell, at, told, ready };
}

test('without rust-analyzer all else works, and the log says how to get it', async () => {
  const { at, told, ask, ready, server } = start(join(root, 'nothing-here'));
  await ready;
  assert.deepEqual((await at('textDocument/completion', '{film.title}', '{film.|}')).items ?? [], []);
  assert.ok((await ask('textDocument/completion', { textDocument: { uri: pathToFileURL(join(root, 'resources/rsx/page.rsx')).href }, position: { line: 5, character: 9 } })).result.length > 0);
  const said = told.filter(({ method }) => method === 'window/logMessage');
  assert.equal(said.length, 1);
  assert.match(said[0].params.message, /rustup component add rust-analyzer/);
  server.kill();
});

const { status } = spawnSync('rust-analyzer', ['--version'], { cwd: root });
// CI has it. Elsewhere this says so instead of passing.
test('with rust-analyzer', { skip: status !== 0 && !process.env.CI && 'rust-analyzer is not installed', timeout: 90_000 }, async (t) => {
  const { at, ask, tell, ready } = start();
  await ready;
  const labels = async (from, to) => (await at('textDocument/completion', from, to)).items.sort((a, b) => ((a.sortText ?? a.label) < (b.sortText ?? b.label) ? -1 : 1)).map(({ label }) => label.replace(/\(.*/, ''));

  await t.test('fields, in a closure in the markup, behind a letter that is two bytes', async () => {
    const found = await labels('{film.title}', '{film.|}');
    assert.deepEqual(found.slice(0, 2).sort(), ['id', 'title']);
  });
  await t.test('in an attribute, in a tag that has no end yet, and in Rust around the markup', async () => {
    assert.ok((await labels('film={films[0]} />', 'film={films[0].|}')).includes('title'));
    assert.ok((await labels('<main>', 'let first = films.|;\n    <main>')).includes('first'));
    assert.ok((await labels('use crate::Film;', 'use crate::|;')).includes('Film'));
  });
  await t.test('names of components stay ours, and text has nothing', async () => {
    assert.deepEqual((await at('textDocument/completion', '<Card ', '<Ca|rd ')).map(({ label }) => label), ['Card']);
    assert.deepEqual(await at('textDocument/completion', 'é ', 'é film.|'), []);
  });
  await t.test('what it is, and where', async () => {
    assert.match(JSON.stringify((await at('textDocument/hover', '{film.title}', '{film.ti|tle}')).contents), /title: String/);
    const [to] = [await at('textDocument/definition', '{film.title}', '{film.ti|tle}')].flat();
    assert.ok((to.targetUri ?? to.uri).endsWith('/src/main.rs'));
    const [own] = [await at('textDocument/definition', 'key={film.id}', 'key={fi|lm.id}')].flat();
    assert.ok((own.targetUri ?? own.uri).endsWith('/page.rsx'));
    assert.equal((own.targetSelectionRange ?? own.range).start.line, 4);
  });
  await t.test('a suggestion brings its `use` line', async () => {
    const { items } = await at('textDocument/completion', '{film.title}', '{hidden_in|}');
    const item = items.find(({ label }) => label.startsWith('hidden_in_here'));
    assert.ok(item, items.map(({ label }) => label).join());
    const { result } = await ask('completionItem/resolve', item);
    assert.match(JSON.stringify(result.additionalTextEdits), /deep::hidden_in_here/);
  });
  await t.test('a field that was added in another file', async () => {
    put('src/main.rs', MAIN.replace('pub title: String', 'pub title: String, pub year: u32'));
    tell('workspace/didChangeWatchedFiles', { changes: [{ uri: pathToFileURL(join(root, 'src/main.rs')).href, type: 2 }] });
    assert.ok((await labels('{film.title}', '{film.|}')).includes('year'));
  });
});
