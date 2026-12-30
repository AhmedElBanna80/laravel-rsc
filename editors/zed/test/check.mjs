// The grammar and the colours, without Zed. test/try.py is the one with Zed.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const zed = join(dirname(fileURLToPath(import.meta.url)), '..');
const repository = join(zed, '../..');
const grammar = join(zed, 'grammar');
const run = (command, args, cwd = grammar) => execFileSync(command, args, { cwd, encoding: 'utf8', maxBuffer: 1e9, stdio: ['ignore', 'pipe', 'pipe'] });
const treeSitter = (...args) => run(join(zed, 'node_modules/.bin/tree-sitter'), args);
const folder = mkdtempSync(join(tmpdir(), 'rsx-'));

try {
  const parser = join(grammar, 'src/parser.c');
  const committed = readFileSync(parser);
  treeSitter('generate');
  assert.ok(committed.equals(readFileSync(parser)), 'the parser was out of date: `npm run grammar` made it again, commit it');

  /** The tree of a text. It fails where the grammar does not know what it reads. */
  const tree = (text) => {
    const file = join(folder, 'page.rsx');
    writeFileSync(file, text);
    try {
      return treeSitter('parse', '--no-ranges', file);
    } catch (error) {
      throw new Error(`not read: ${text}\n${error.stdout}`);
    }
  };
  const isMarkup = (code) => assert.match(tree(`fn f() -> Node {\n${code}\n}`), /jsx_/, code);
  const isRust = (code) => assert.doesNotMatch(tree(`fn f() {\n${code}\n}`), /jsx_/, code);

  // All pages of the examples, and those that the compiler must refuse for what they say and not for how it is written.
  const pages = run('git', ['ls-files', '*.rsx'], repository).trim().split('\n').map((file) => join(repository, file)).filter((file) => !file.includes('/fixture/resources/wrong'));
  assert.ok(pages.length > 30, `only ${pages.length} pages`);
  const list = join(folder, 'pages');
  writeFileSync(list, pages.join('\n'));
  treeSitter('parse', '--quiet', '--paths', list);

  // As `jsx_ahead` in crates/inertia-rsc-build/src/parse.rs tells them apart.
  for (const code of [
    '<main>a</main>', '<></>', '<br/>', '<My.Tab open />', '<svg:rect x="1" />', 'return <p/>;', 'if a { <b/> } else { <></> }', 'let a = 1; <p>{a}</p>',
    'rows.iter().map(|row| <li>{row}</li>)', 'match a { 1 => <p/>, _ => <b/> }', 'vec![<li/>, <li>b</li>]', '<a data-x=\'1\' {...rest} type="b" // no\n />',
    'vec![rows.iter().map(|r| <li>https://a.b</li>)]', 'vec![rows.iter().map(|r| <li>5" pipe</li>)]', 'm!(match a { 1 => <li>:) {r}</li>, _ => <b/> })',
    'm! { let a = <p>it\'s</p>; <b>a // b</b> }', 'm!(|| { return <p>:(</p> })', '<été>a</été>', 'm!(a == <b>// c</b>)', '<dynamic a />', `<p>Don't // wait & "go" R&amp;D > &#125; {/* no */}</p>`, 'if a { return <p/>; } <main/>', 'Ok(<>a</>)',
  ]) isMarkup(code);
  for (const code of [
    'a < b', 'a <b', 'let v: Vec<Place> = vec![];', '<T as Trait>::f()', '<String>::new()', '<Vec<u8>>::new()', '<Token![,]>::default()', 'f::<u8>()', 'assert!(a < b, "x")',
    'if a.len() < 3 && b > 1 {}', '1 << 2', 'S { a: <dyn Place>::f() }', 'm!(a <= b, c | d < e, HashMap<K, V>)', 'vec![Vec::<u8>::new()]',
  ]) isRust(code);

  // Zed takes the last of the colours that fit.
  const page = join(folder, 'page.rsx');
  const text = `pub fn page(venue: &Venue) -> Node {
    <main className="page">
        Don't wait // for &amp; it
        {names.map(|name| <li key={name.id}>{"text"}</li>)}
        <Card.Head open />
    </main>
}
// said
const MOST: u8 = 3;`;
  writeFileSync(page, text);
  const languages = join(zed, 'languages/rsx');
  for (const file of readdirSync(languages)) if (file.endsWith('.scm')) treeSitter('query', join(languages, file), page);
  const colours = new Map();
  for (const [, pattern, name, row, column, end, found] of treeSitter('query', '--captures', join(languages, 'highlights.scm'), page).matchAll(/pattern: *(\d+), capture: \d+ - ([\w.]+), start: \((\d+), (\d+)\), end: \(([\d, ]+)\), text: `([^`]*)`/g)) {
    const at = `${row},${column},${end}`;
    if (!(colours.get(at)?.pattern > +pattern)) colours.set(at, { pattern: +pattern, name, found });
  }
  const colour = (found) => new Set([...colours.values()].filter((one) => one.found === found).map(({ name }) => name));
  for (const [found, name] of Object.entries({
    fn: 'keyword', page: 'function', Venue: 'type', main: 'tag', li: 'tag', 'Card.Head': 'type', className: 'attribute', open: 'attribute', '"page"': 'string', '&amp;': 'string.escape',
    '"text"': 'string', id: 'property', map: 'function.method', '</': 'punctuation.bracket', '/>': 'punctuation.bracket', '// said': 'comment', MOST: 'constant', u8: 'type.builtin', 3: 'number',
  })) assert.deepEqual([...colour(found)], [name], found);
  assert.ok(![...colours.values()].some(({ found }) => /wait|for/.test(found)), 'the text of a page has a colour');

  // Each line is as deep as Zed makes it: one deeper when something starts on the line before that goes on here, and as
  // deep as the first line of what ends between the two. (`suggest_autoindents` in Zed's crates/language/src/buffer.rs.)
  const typed = `pub fn page(
    a: u8,
) -> Node {
    let rows = vec![
        <li>a</li>,
    ];
    match a {
        1 => call(
            2,
        ),
        _ => {}
    }
    <main
        className="page"
    >
        <Card
            a={1}
        />
        <p>
            {rows
                .iter()}
        </p>
        text
    </main>
}
struct Props {
    a: u8,
}
`;
  writeFileSync(page, typed);
  const matches = treeSitter('query', join(languages, 'indents.scm'), page).split(/^ *pattern: \d+$/m).slice(1).map((match) => {
    const at = (name) => { const found = new RegExp(`capture: (?:\\d+ - )?${name}, start: \\((\\d+), (\\d+)\\), end: \\((\\d+), (\\d+)\\)`).exec(match); return found && found.slice(1).map(Number); };
    const [whole, start, end] = ['indent', 'start', 'end'].map(at);
    return { start: start ? start.slice(2) : whole.slice(0, 2), to: end ? end.slice(0, 2) : whole.slice(2) };
  });
  assert.ok(matches.length > 0);
  const lines = typed.split('\n').slice(0, -1);
  const isAfter = (a, b) => (a[0] - b[0] || a[1] - b[1]) > 0;
  const longer = (one) => (other) => String(other.start) === String(one.start) && isAfter(other.to, one.to);
  const ranges = matches.filter((one) => one.start[0] !== one.to[0] && !matches.some(longer(one))).map(({ start, to }) => ({ from: start[0], to }));
  const depths = [];
  lines.forEach((line, row) => {
    const at = (row) => [row, /\S/.exec(lines[row]).index];
    if (row === 0) return depths.push(0);
    const earlier = ranges.filter(({ from }) => from < row);
    const ended = Math.min(...earlier.filter(({ to }) => isAfter(to, at(row - 1)) && !isAfter(to, at(row))).map(({ from }) => from));
    const goesOn = earlier.some(({ from, to }) => from === row - 1 && isAfter(to, at(row)));
    depths.push(ended < row - 1 ? depths[ended] : depths[row - 1] + (goesOn && ended !== row - 1 ? 1 : 0));
  });
  assert.deepEqual(lines.map((line, row) => '    '.repeat(depths[row]) + line.trim()), lines);

  // Zed takes the grammar from this commit.
  const manifest = readFileSync(join(zed, 'extension.toml'), 'utf8');
  const rev = manifest.match(/^rev = "(.*)"$/m)[1];
  assert.equal(run('git', ['diff', '--stat', rev, '--', 'src', 'grammar.js', 'rust.js']), '', '`rev` in extension.toml is not a commit with this grammar');
  const { version } = JSON.parse(readFileSync(join(repository, 'package.json'), 'utf8'));
  for (const [file, content] of [['extension.toml', manifest], ['Cargo.toml', readFileSync(join(zed, 'Cargo.toml'), 'utf8')]]) assert.ok(content.includes(`\nversion = "${version}"`), `${file} is not ${version}`);
  console.log(`PASS  the grammar reads ${pages.length} pages, and the colours are right`);
} finally {
  rmSync(folder, { recursive: true });
}
