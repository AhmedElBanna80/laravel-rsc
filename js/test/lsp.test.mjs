// The language server, asked as an editor asks it. `cargo` is a script that repeats what the
// compiler wrote for such mistakes.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test, { after } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { tagAt } from '../dist/editor.js';

const root = mkdtempSync(join(tmpdir(), 'lsp é '));
const put = (path, text) => {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
};
const PAGE = `use crate::parts::Footer;

struct CardProps {
    /// Shown first.
    pub title: String,
    #[allow(dead_code)]
    pub scores: HashMap<String, u32>,
}
fn Card(props: CardProps) -> Node { <p>{props.title}</p> }

pub fn page(venue: &Venue) -> Node {
    <main>
        <Card title="a > b" scores={scores()} />
        <Badge label={venue.id} tone="info" />
        <Footer />
    </main>
}
`;
put('Cargo.toml', '');
put('resources/rsx/pages.rsx', PAGE);
put('src/parts.rs', 'pub fn Footer() -> Node { todo!() }\n');
put('resources/js/components/Badge.tsx', "import x from 'y';\n\nexport default function Badge() {}\n");
put(
  'resources/js/client-props.json',
  JSON.stringify({
    inputs: { 'components/Badge.tsx': '' },
    components: {
      Badge: {
        props: [
          { name: 'label', optional: false, type: { kind: 'string' } },
          { name: 'tone', optional: true, type: { kind: 'strings', values: ['info', 'warning'] } },
          { name: 'tags', optional: true, type: { kind: 'array', item: { kind: 'nullable', inner: { kind: 'string' } } } },
        ],
      },
    },
  }),
);
const line = (text) => PAGE.split('\n').findIndex((line) => line.includes(text));
const compiled = (text) => `${text}::inertia_rsc::props::required::<::inertia_rsc::props::ts::string, _>(venue.id), "tone"`;
const span = (at, text, from, to) => ({ file_name: '/t/build/x/out/rsx/pages.rs', line_start: at + 1, column_start: from + 1, column_end: to + 1, is_primary: true, text: [{ text }] });
const code = compiled('    f(');
const wrong = {
  level: 'error',
  message: 'evaluation panicked: `body` of `Draft`: the action needs it',
  spans: [{ ...span(4, '', 0, 1), file_name: 'crates/inertia-rsc/src/props.rs' }],
  children: [],
};
const messages = [
  { level: 'error', message: '`u32` cannot be passed to a client component prop of TypeScript type `inertia_rsc::props::ts::string`', spans: [span(line('<Badge'), code, code.indexOf('_>'), code.indexOf('_>') + 1)], children: [] },
  wrong,
  { level: 'note', message: 'erroneous constant encountered', spans: [span(line('<Card'), 'x', 0, 1)], children: [] },
  { level: 'warning', message: 'unused import: `crate::parts::Footer`', spans: [{ ...span(0, 'use crate::parts::Footer;', 4, 24), label: 'not used here' }], children: [] },
  { level: 'error', message: 'in another file', spans: [{ ...span(0, '', 0, 1), file_name: 'src/main.rs' }], children: [] },
];
put('cargo.mjs', `import { existsSync, readFileSync } from 'node:fs';
if (existsSync('slow')) {
  const { spawn } = await import('node:child_process');
  const { writeFileSync } = await import('node:fs');
  const child = spawn(process.execPath, ['-e', 'setTimeout(() => {}, 30000)'], { stdio: 'inherit' });
  writeFileSync('child', String(child.pid));
  await new Promise(() => {});
}
if (existsSync('stale')) { console.log('{ not JSON'); console.error('error: failed to run custom build command\\n  --- stderr\\n  client-props.json is out of date'); process.exit(101); }
if (existsSync('fine')) process.exit(0);
if (existsSync('syntax')) { console.error('  --- stderr\\n  resources/rsx/pages.rsx:14:10: <Badge> has no prop \`x\`'); process.exit(101); }
console.log(readFileSync('messages', 'utf8'));`);
put('messages', messages.map((message) => JSON.stringify({ reason: 'compiler-message', message })).join('\n'));

const server = spawn(process.execPath, [fileURLToPath(new URL('../dist/props/cli.js', import.meta.url)), 'lsp'], { stdio: ['pipe', 'pipe', 'inherit'] });
after(() => {
  server.kill();
  rmSync(root, { recursive: true, force: true });
});
const waiting = new Map();
const told = [];
const requests = [];
let hears = () => {};
let rest = Buffer.alloc(0);
server.stdout.on('data', (data) => {
  rest = Buffer.concat([rest, data]);
  for (;;) {
    const head = rest.indexOf('\r\n\r\n');
    if (head < 0) return;
    const length = Number(/\d+/.exec(rest.toString('latin1', 0, head))[0]);
    if (rest.length < head + 4 + length) return;
    const message = JSON.parse(rest.toString('utf8', head + 4, head + 4 + length));
    rest = rest.subarray(head + 4 + length);
    if (message.id === undefined) (told.push(message), hears());
    else if (message.method) requests.push(message);
    else waiting.get(message.id)(message);
  }
});
const write = (message) => {
  const body = Buffer.from(JSON.stringify({ jsonrpc: '2.0', ...message }));
  const all = Buffer.concat([Buffer.from(`Content-Length: ${body.length}\r\n\r\n`), body]);
  // In two pieces, as a pipe may cut it.
  server.stdin.write(all.subarray(0, 30));
  setImmediate(() => server.stdin.write(all.subarray(30)));
  return new Promise((resolve) => setImmediate(resolve));
};
let id = 0;
const ask = async (method, params) => {
  const answer = new Promise((resolve) => waiting.set(++id, resolve));
  await write({ id, method, params });
  return answer;
};
const uri = pathToFileURL(join(root, 'resources/rsx/pages.rsx')).href;
const on = (text, letters = 1) => {
  const at = PAGE.indexOf(text) + letters;
  const before = PAGE.slice(0, at).split('\n');
  return { textDocument: { uri }, position: { line: before.length - 1, character: before.at(-1).length } };
};
const marks = async () => {
  if (told.length === 0) await new Promise((resolve) => (hears = resolve));
  return told.shift().params;
};

test('it says what it can do', async () => {
  const { result } = await ask('initialize', { initializationOptions: { build: `${process.execPath} cargo.mjs`, rustAnalyzer: false } });
  assert.equal(result.capabilities.definitionProvider, true);
  assert.equal((await ask('textDocument/unknown', {})).error.code, -32601);
});

test('it asks to be told of files that change', async () => {
  await write({ method: 'initialized', params: {} });
  assert.equal((await ask('textDocument/unknown', {})).error.code, -32601);
  assert.deepEqual(requests, [], 'not of an editor that cannot');
  const able = spawn(process.execPath, server.spawnargs.slice(1), { stdio: ['pipe', 'pipe', 'inherit'] });
  let text = '';
  able.stdout.setEncoding('utf8').on('data', (data) => (text += data));
  const say = (message) => able.stdin.write(`Content-Length: ${Buffer.byteLength(JSON.stringify(message))}\r\n\r\n${JSON.stringify(message)}`);
  say({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { capabilities: { workspace: { didChangeWatchedFiles: { dynamicRegistration: true } } } } });
  say({ jsonrpc: '2.0', method: 'initialized', params: {} });
  while (!text.includes('client/registerCapability')) await once(able.stdout, 'data');
  const { id, params } = JSON.parse(/\{[^\r]*registerCapability[^\r]*\}/.exec(text)[0]);
  assert.deepEqual(params.registrations[0].registerOptions.watchers, ['**/*.rs', '**/*.rsx', '**/Cargo.toml', '**/client-props.json'].map((globPattern) => ({ globPattern })));
  text = '';
  say({ jsonrpc: '2.0', id, result: null });
  say({ jsonrpc: '2.0', id: 2, method: 'shutdown' });
  while (!text.includes('"id":2')) await once(able.stdout, 'data');
  assert.ok(!text.includes('error'), text); // The editor's answer is not a question.
  able.kill();
});

test("the compiler's errors are at their place in the markup", async () => {
  await write({ method: 'textDocument/didOpen', params: { textDocument: { uri, text: PAGE } } });
  const { diagnostics, uri: of } = await marks();
  assert.equal(of, uri);
  const lines = PAGE.split('\n');
  const seen = diagnostics.map(({ range, severity, message }) => [lines[range.start.line].slice(range.start.character, range.end.character), severity, message]);
  assert.deepEqual(seen, [
    ['venue.id', 1, '`u32` cannot be passed to a client component prop of TypeScript type `string`'],
    ['<Card title="a > b" scores={scores()} />', 1, '`body` of `Draft`: the action needs it'],
    ['crate::parts::Footer', 2, 'unused import: `crate::parts::Footer`: not used here'],
  ]);
});

test('a mistake that the compiler of the markup finds, and then none', async () => {
  put('syntax', '');
  await write({ method: 'textDocument/didSave', params: { textDocument: { uri } } });
  const [{ range, message }] = (await marks()).diagnostics;
  assert.deepEqual([range.start, range.end, message], [{ line: 13, character: 9 }, { line: 13, character: 14 }, '<Badge> has no prop `x`']);
  put('fine', '');
  await write({ method: 'workspace/didChangeWatchedFiles', params: { changes: [{ uri: pathToFileURL(join(root, 'target/debug/build/x/out/pages.rs')).href, type: 2 }] } });
  await new Promise((resolve) => setTimeout(resolve, 600));
  assert.deepEqual(told, [], 'what a build writes starts another build');
  await write({ method: 'workspace/didChangeWatchedFiles', params: { changes: [{ uri: pathToFileURL(join(root, 'src/parts.rs')).href, type: 2 }] } });
  assert.deepEqual((await marks()).diagnostics, []);
});

test('a build that fails without a place, and one that is replaced', async () => {
  const save = () => write({ method: 'textDocument/didSave', params: { textDocument: { uri } } });
  put('stale', '');
  await save();
  assert.match((await marks()).message, /client-props\.json is out of date/);
  rmSync(join(root, 'stale'));

  put('slow', '');
  await save();
  const child = join(root, 'child');
  while (!existsSync(child) || !readFileSync(child, 'utf8')) await new Promise((resolve) => setTimeout(resolve, 20));
  const pid = Number(readFileSync(child, 'utf8'));
  rmSync(join(root, 'slow'));
  rmSync(join(root, 'fine')); // So that there is something to say.
  await save();
  await marks();
  assert.throws(() => process.kill(pid, 0), /ESRCH/);
});

waiting.set(null, () => {});
test('what is no request, and a file from elsewhere, do no harm', async () => {
  server.stdin.write('Content-Length: 5\r\n\r\n{ no!');
  for (const other of ['file://server/a.rsx', 'untitled:1', 'file:///a%2Fb.rsx']) await write({ method: 'textDocument/didSave', params: { textDocument: { uri: other } } });
  mkdirSync(join(root, 'src/folder.rs'), { recursive: true });
  assert.ok((await ask('textDocument/hover', on('<Card', 3))).result);
});

test('from a component to its file', async () => {
  const to = async (text) => (await ask('textDocument/definition', on(text, 2))).result;
  const client = await to('<Badge');
  assert.ok(client.uri.endsWith('/components/Badge.tsx'));
  assert.deepEqual(client.range.start, { line: 2, character: 0 });
  assert.deepEqual((await to('<Card')).range.start, { line: line('fn Card'), character: 3 });
  assert.ok((await to('<Footer')).uri.endsWith('/src/parts.rs'));
  assert.equal(await to('<main'), null);
});

test('what a component takes', async () => {
  const shown = async (text, letters) => (await ask('textDocument/hover', on(text, letters))).result?.contents.value;
  assert.match(await shown('<Badge', 3), /label: string\n {2}tone\?: 'info' \| 'warning'\n {2}tags\?: \(string \| null\)\[\]/);
  assert.match(await shown('<Card', 3), /title: String\n {2}scores: HashMap<String, u32>\n/);
  assert.match(await shown('tone="info"', 2), /tone\?: 'info' \| 'warning'/);
  assert.equal(await shown('venue.id', 2), undefined);
});

test('while typing', async () => {
  const labels = async (text, typed) => {
    const all = PAGE.replace('<Footer />', text);
    await write({ method: 'textDocument/didChange', params: { textDocument: { uri }, contentChanges: [{ text: all }] } });
    const before = all.slice(0, all.indexOf(text) + typed.length).split('\n');
    const { result } = await ask('textDocument/completion', { textDocument: { uri }, position: { line: before.length - 1, character: before.at(-1).length } });
    return result.map(({ label }) => label).join();
  };
  assert.equal(await labels('<', '<'), 'Badge,Card,Footer');
  assert.equal(await labels('<Ba', '<Ba'), 'Badge,Card,Footer');
  assert.equal(await labels('<Badge  />', '<Badge '), 'label,tone,tags');
  assert.equal(await labels('<Badge label="x"  />', '<Badge label="x" '), 'tone,tags');
  assert.equal(await labels('<Badge label="x" to />', '<Badge label="x" to'), 'tone,tags');
  assert.equal(await labels('<Badge label="x y" />', '<Badge label="x '), '');
  assert.equal(await labels('<p>a </p>', '<p>a '), '');
  assert.equal(await labels('<Badge \n        <Badge label="x" />', '<Badge '), 'label,tone,tags');
});

test('tags inside expressions, and Rust that looks like a tag', () => {
  const at = (text, mark = '|') => tagAt(text.replace(mark, ''), text.indexOf(mark));
  assert.equal(at('<List items={items.map(|x| <Row a={x} ^/>)} />', '^').name, 'Row');
  assert.equal(at('<List items={if a > b { 1 } else { 2 }} ^/>', '^').name, 'List');
  assert.equal(at('let a: Vec<Place> = x^;', '^'), undefined);
  for (const rust of [`'"'`, `'{'`, `r#"a"{"#`, '/* { */ 1', "f::<'a>(1)"]) assert.equal(at(`<Row sep={${rust}} /><p>te^xt</p>`, '^'), undefined, rust);
  const start = performance.now();
  tagAt('<Row a '.repeat(20_000), 139_000);
  assert.ok(performance.now() - start < 1000);
  assert.equal(at('<Row a="{" ^b="1" />', '^').attribute, 'b');
});
