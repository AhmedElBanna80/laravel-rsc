// The view of an `.rsx` file that rust-analyzer gets.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';

import { rustView } from '../dist/rust-view.js';

const view = (text) => rustView(text).text;

test('markup becomes blocks, and Rust stays at its place', () => {
  assert.equal(view('<li key={film.id} className="a">Hi {film.title}</li>'), '{       {film.id}                  {film.title}    }');
  assert.equal(view('f(<><br /></>)'), 'f({ {    }  })');
  assert.equal(view('<Card {...card} />'), '{     {   card}  }');
  assert.equal(view('films.map(|film| <p>{film}\n</p>)'), 'films.map(|film| {  {film}\n   })');
});

test('Rust that looks like markup', () => {
  for (const rust of ['a < b', '<T as Into<U>>::into(x)', 'let a: Vec<String> = vec![];', 'r#"<p>"#', "'<'", '// <p>\nx', '/* /* */ <p> */ x', "fn f<'a>(x: &'a str) {}"]) assert.equal(view(rust), rust);
});

test('while typing, what is around it stays Rust', () => {
  const balanced = (text) => [...view(text)].reduce((depth, letter) => depth + (letter === '{') - (letter === '}'), 0);
  assert.equal(view('<ul><li>{film.}</ul>'), '{   {  }{film.}    }'); // `<li>` has no end yet, so its block ends where there is room.
  for (const text of ['<p>{a.}', '<p><Card a={b.} </p>', '<p>a <b c="', '<', '<p', '<a>{x</a>']) assert.equal(view(text).length, text.length, text);
  assert.equal(balanced('<main><Card a={b.} </main> '), 0);
});

test('where Rust is', () => {
  const at = (text) => rustView(text.replace('|', '')).isRust(text.indexOf('|'));
  for (const text of ['let a = b.|;', '<p>{a.|}</p>', '<p a={|} />', '<p />|;', '<p>{x.map(|_| <i>{y.z}</i>).}</p>']) assert.ok(at(text), text);
  for (const text of ['<p|>a</p>', '<p>a.|</p>', '<p a="b.|" />', '<p>{a}|<b /></p>', '<p>{x} </p|>']) assert.ok(!at(text), text);
});

test('the view of every .rsx file here is Rust, line by line at the same place', () => {
  const root = new URL('../..', import.meta.url).pathname;
  const files = globSync('{examples,tests,crates}/**/*.rsx', { cwd: root, exclude: (path) => /node_modules|target/.test(path) });
  assert.ok(files.length > 10);
  for (const file of files) {
    const text = readFileSync(join(root, file), 'utf8');
    const seen = view(text);
    assert.deepEqual(seen.split('\n').map((line) => line.length), text.split('\n').map((line) => line.length), file);
    const { status, stderr } = spawnSync('rustfmt', ['--edition', '2024', '--emit', 'stdout'], { input: seen, cwd: root, encoding: 'utf8' });
    assert.equal(status, 0, `${file}: ${stderr}`);
  }
});

test('a long file is quick', () => {
  const start = performance.now();
  view('<Row a={b}>x</Row>'.repeat(20_000));
  view('<p>'.repeat(3_000));
  assert.ok(performance.now() - start < 1500, `${performance.now() - start}`);
});
