// Each folder of the library has an EGM.md, which says what it offers and what must stay true. A name that
// one cites with its file is in that file, and of `a.b` or `A::b` at least `b`.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const there = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], { cwd: root, encoding: 'utf8' }).split('\n').filter((file) => file && existsSync(join(root, file)));
const contracts = there.filter((file) => /(^|\/)EGM\.md$/.test(file));
const read = (file) => readFileSync(join(root, file), 'utf8');
const isFile = (file) => existsSync(join(root, file)) && statSync(join(root, file)).isFile();

/** A file as an EGM.md names it: from its own folder, from the root, or from a folder that all of them mean. */
const placeOf = (contract, file) => [join(dirname(contract), file), file, join(dirname(contract), 'src', file), join('.github/workflows', file), join('crates/inertia-rsc/src', file), join('crates', file)].find(isFile);
const quoted = (text) => [...text.matchAll(/`([^`]+)`/g)].map(([, name]) => name);

/** `[file.rs: `name`, `other`; other.ts: `name`]`, and file.rs:`name`, `other` in a table, as pairs of a file and a name in it. */
function named(contract, text) {
  const parts = [...text.matchAll(/\[([^[\]]*:[^[\]]*)\](?!\()/g)].flatMap(([, inside]) => inside.replaceAll(/\s+/g, ' ').split(/; ?/));
  const inTables = [...text.matchAll(/^\|.*\|$/gm)].flatMap(([row]) => row.match(/[\w./-]+\.\w+:`[^`]+`(, `[^`]+`)*/g) ?? []);
  return [...parts, ...inTables].flatMap((part) => {
    const at = part.indexOf(':');
    const file = part.slice(0, at).trim();
    return at < 0 ? [] : quoted(part.slice(at + 1)).map((name) => ({ file, place: placeOf(contract, file), name }));
  });
}

/** Not only as a part of a longer word. */
const hasWord = (code, name) => {
  const word = name.replaceAll(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return new RegExp(`${/^\w/.test(name) ? '(?<!\\w)' : ''}${word}${/\w$/.test(name) ? '(?!\\w)' : ''}`).test(code);
};
/** `a.b` and `A::b` are there when `b` is. */
const has = (code, name) => hasWord(code, name) || (/^\w+((\.|::)\w+)+$/.test(name) && !/\.(json|ts|md|yml|html)$/.test(name) && hasWord(code, name.split(/[.:]+/).at(-1)));

test('what each EGM.md names is in the code', () => {
  let count = 0;
  const wrong = [];
  for (const contract of contracts) {
    for (const { file, place, name } of named(contract, read(contract))) {
      count++;
      if (!place) wrong.push(`${contract}: there is no file ${file}`);
      else if (!has(read(place), name)) wrong.push(`${contract}: ${place} has no ${name}`);
    }
  }
  assert.deepEqual(wrong, [], 'change the EGM.md with the code');
  assert.ok(count > 500, `only ${count} names were found: are they written in another way now?`);
});

test('the names shared by Rust and the npm package are checked on both sides', () => {
  const rows = read('js/src/EGM.md').split('### Names shared with Rust')[1].split('\n## ')[0].split('\n').filter((line) => line.startsWith('| ')).slice(2);
  assert.ok(rows.length > 20, `${rows.length} rows`);
  const wrong = [];
  for (const row of rows) {
    const [shared, here, inRust] = row.split(' | ');
    assert.match(here, /^[\w/-]+\.tsx?:`/, row);
    assert.match(inRust, /^[\w./-]+\.rs:`/, row);
    for (const side of [here, inRust]) {
      // Headers are written in small letters in Rust, and a `.` in a regular expression as `\\.`.
      const code = [...side.matchAll(/([\w./-]+\.\w+):`/g)].map(([, file]) => read(placeOf('js/src/EGM.md', file))).join('\n').replaceAll('\\.', '.').toLowerCase();
      wrong.push(...quoted(shared).filter((name) => !hasWord(code, name.split('…')[0].toLowerCase())).map((name) => `${name} is not in ${side}`));
    }
  }
  assert.deepEqual(wrong, []);
});

test('the files that an EGM.md names are there', () => {
  const wrong = contracts.flatMap((contract) => {
    const text = read(contract).replaceAll(/```[^]*?```/g, '');
    // `[test/check.mjs]` and `[one.rs: `name`; two.rs]`, but not a link, which has a test of its own.
    const cited = [...text.matchAll(/\[([^[\]]+)\](?!\()/g)].flatMap(([, inside]) => inside.replaceAll(/`[^`]*`|"[^"]*"/g, '').match(/[\w./-]+\.(rs|tsx?|mjs|py|lua|json|sh|md|yml)\b/g) ?? []);
    return [...cited, ...quoted(text).filter((name) => /^[\w./-]+\.(rs|tsx?|mjs|py|lua)$/.test(name))]
      .filter((name) => !there.some((file) => `/${file}`.endsWith(`/${name}`)))
      .map((name) => `${contract}: ${name}`);
  });
  assert.deepEqual(wrong, []);
});

test('the public names of the npm package are those in its EGM.md', () => {
  const rows = [...read('js/src/EGM.md').matchAll(/^\| `inertia-rsc([^`]*)` \[([^\]]+)\] \| (.*) \|$/gm)];
  const entries = Object.keys(JSON.parse(read('package.json')).exports).filter((entry) => !entry.endsWith('.json'));
  assert.deepEqual(rows.map(([, entry]) => `.${entry}`).sort(), entries.sort());
  for (const [, , file, names] of rows) {
    // vite.ts has the text of a module in it, which exports other things.
    const code = read(`js/src/${file}`).replaceAll(/return `[^`]*`/g, '');
    const exported = new Set([
      ...[...code.matchAll(/^export (?:default )?(?:async )?(?:function|const|class|interface|type) (\w+)/gm)].map(([, name]) => name),
      ...[...code.matchAll(/^export default (\w+);/gm)].map(([, name]) => name),
      ...[...code.matchAll(/^export (?:type )?\{([^}]*)\}/gm)].flatMap(([, list]) => list.split(',').map((name) => name.trim().split(' as ').at(-1).replace(/^type /, '')).filter(Boolean)),
    ]);
    assert.doesNotMatch(code, /^export (\*|let|enum|abstract|declare|namespace)/m, `${file}: this test does not read such an export`);
    const said = new Set(quoted(names));
    assert.deepEqual([...said].filter((name) => !exported.has(name)), [], `${file} does not export these`);
    // "The props of the four components" stands for some.
    assert.deepEqual([...exported].filter((name) => !said.has(name) && !(/and the props of/.test(names) && name.endsWith('Props'))), [], `${file} exports more`);
  }
});

test('each link in an EGM.md leads to a file', () => {
  const links = contracts.flatMap((contract) => [...read(contract).matchAll(/\]\(([^)#]+)[^)]*\)/g)].map(([, to]) => ({ contract, to })));
  const wrong = links.filter(({ contract, to }) => !to.includes('://') && !existsSync(join(root, dirname(contract), to)));
  assert.deepEqual(wrong, []);
});

test('each folder with code of the library has an EGM.md', () => {
  const leftOut = read('.egmignore').split('\n').filter((line) => line && !line.startsWith('#'));
  const folders = new Set(there.filter((file) => /\.(rs|tsx?|m?js|py|sh|lua)$/.test(file) && !leftOut.some((folder) => file.startsWith(folder) || file.includes(`/${folder}`))).map(dirname));
  folders.delete('.');
  assert.ok(folders.size >= 10, [...folders].join());
  assert.deepEqual([...folders].filter((folder) => !contracts.includes(`${folder}/EGM.md`)), []);
});

test('no file has what a merge leaves when two changes meet', () => {
  const marker = /^(<{7}|>{7}) /m;
  const texts = there.filter((file) => /\.(md|rs|rsx|[cm]?[jt]sx?|json|toml|ya?ml|sh|py)$/.test(file) && isFile(file));
  assert.ok(texts.length > 300);
  assert.deepEqual(texts.filter((file) => marker.test(read(file))), []);
});
