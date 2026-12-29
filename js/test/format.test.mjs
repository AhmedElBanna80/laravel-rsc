// The formatter, `inertia-rsc fmt`.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { globSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test, { after } from 'node:test';
import { fileURLToPath } from 'node:url';

import { format, FormatError, optionsFor, parse } from '../dist/format.js';

const root = fileURLToPath(new URL('../..', import.meta.url));
const options = { cwd: root };
const page = (markup) => `fn page() -> Node {\n    ${markup}\n}\n`;
const markup = (text) => format(page(text), options).replace(/^.*\n {4}/, '').replace(/\n}\n$/, '').replaceAll('\n    ', '\n');

test('indentation, spaces in tags, and Rust as rustfmt has it', () => {
  assert.equal(
    markup('<main   className="a"\n id={ x+1 }>\n<h1>{title  }</h1>\n\n\n        {films.iter( ).map(|film| <li key={film.id}>\n <br/>\n </li>)}\n</main>'),
    '<main className="a" id={x + 1}>\n    <h1>{title}</h1>\n\n    {films.iter().map(|film| <li key={film.id}>\n        <br />\n    </li>)}\n</main>',
  );
});

test('a long tag gets a line for each attribute', () => {
  const long = 'a'.repeat(45);
  assert.equal(markup(`<Card one="${long}" two={${long}} three />`), `<Card\n    one="${long}"\n    two={${long}}\n    three\n/>`);
  assert.equal(markup(`<p className="${long}">${long} ${long}</p>`), `<p className="${long}">\n    ${long} ${long}\n</p>`);
});

test('spaces that mean something stay', () => {
  for (const same of ['<p>a <b>c</b> d</p>', '<p>{a} {b}</p>', '<p> a </p>', '<p>it’s 1 &lt; 2 &amp; é</p>', "<p title='a \"b\"'>x</p>"]) assert.equal(markup(same), same);
  const long = 'a '.repeat(60);
  assert.equal(markup(`<p>${long}</p>`), `<p>${long}</p>`);
});

test('comments, texts of more than one line, and spread', () => {
  for (const same of [
    '<p>\n    {/* not   shown */}\n    x\n</p>',
    '<Card\n    // why\n    a="1"\n/>',
    '<p>{"one\n  two"}</p>',
    '<Card {...card} a="1" />',
    '<p>{x // why\n}</p>', // An address is no comment: '//'.
    '<a>{"https://a.b"}</a>',
    '<p>{if a { "yes" } else { "no" }}</p>',
  ]) assert.equal(markup(same), same);
  assert.equal(markup('<p>{let a = 1; <b>{a}</b>}</p>'), '<p>{\n    let a = 1;\n    <b>{a}</b>\n}</p>');
});

test('what cannot be read is said with its place', () => {
  const said = (text) => {
    try {
      format(text, options);
    } catch (error) {
      assert.ok(error instanceof FormatError);
      return error.message;
    }
  };
  assert.equal(said(page('<p>\n<b></p>')), '3:4: expected </b>');
  assert.equal(said('f(<p>{a'), '1:6: this `{` is never closed');
  assert.match(said('fn page( {}\n'), /\w/);
  assert.match(said(page('<p>{a b}</p>')), /\w/);
});

const files = globSync('{examples,tests,crates}/**/*.rsx', { cwd: root, exclude: (path) => /node_modules|target/.test(path) });
test('all files here: the same meaning, and a second time changes nothing', () => {
  assert.ok(files.length > 10);
  for (const file of files) {
    const text = readFileSync(join(root, file), 'utf8');
    const once = format(text, optionsFor(join(root, dirname(file))));
    assert.equal(format(once, optionsFor(join(root, dirname(file)))), once, file);
    parse(once);
  }
});

test('what rustfmt writes in another way does not stop it', () => {
  const app = mkdtempSync(join(tmpdir(), 'fmt-'));
  after(() => rmSync(app, { recursive: true, force: true }));
  writeFileSync(join(app, 'rustfmt.toml'), 'use_field_init_shorthand = true\n');
  const derives = '#[derive(Clone)]\n#[derive(Debug)]\nstruct A {\n    b: u8,\n}\n';
  assert.equal(format(derives.replace('b: u8', 'b:u8'), optionsFor(app)), derives);
  const short = page('<p a={A { b: b }} />');
  assert.equal(format(short.replace('a={', ' a={'), optionsFor(app)), short);
});

test('line ends of Windows stay', () => {
  const windows = (text) => text.replaceAll('\n', '\r\n');
  const text = page('<p a="1" />');
  assert.equal(format(windows(text), optionsFor(root)), windows(text));
  assert.equal(format(windows(text.replace('<p ', '<p  ')), optionsFor(root)), windows(text));
});

test('a name that the formatter uses itself', () => {
  const text = page('<p a={__rsx0_}>{__rsx0_}</p>');
  assert.equal(format(text, optionsFor(root)), text);
});

test('the command', () => {
  const app = mkdtempSync(join(tmpdir(), 'fmt-'));
  after(() => rmSync(app, { recursive: true, force: true }));
  mkdirSync(join(app, 'resources/rsx/deep'), { recursive: true });
  const [good, bad] = [join(app, 'resources/rsx/deep/a.rsx'), join(app, 'resources/rsx/b.rsx')];
  writeFileSync(join(app, 'Cargo.toml'), '[package]\nedition = "2024"\n');
  writeFileSync(join(app, 'rustfmt.toml'), 'max_width = 60\n');
  writeFileSync(good, page('<p  a="1"/>'));
  writeFileSync(bad, page('<p>'));
  const run = (...args) => {
    const { status, stdout, stderr } = spawnSync(process.execPath, [join(root, 'js/dist/props/cli.js'), 'fmt', ...args], { cwd: app, encoding: 'utf8' });
    return [status, stdout + stderr];
  };
  assert.deepEqual(run('--check', 'resources/rsx/deep'), [1, 'resources/rsx/deep/a.rsx is not formatted.\n']);
  assert.deepEqual(run(), [1, '1 of 2 files changed.\nresources/rsx/b.rsx:2:8: write `&#125;` for a literal `}`\n']);
  assert.equal(readFileSync(good, 'utf8'), page('<p a="1" />'));
  assert.equal(readFileSync(bad, 'utf8'), page('<p>'));
  assert.deepEqual(run('--check', good), [0, '']);
  assert.equal(run('nothing')[0], 1);
  assert.equal(optionsFor(dirname(good)).width, 60);
});
