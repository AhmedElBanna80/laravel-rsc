// Each folder of the library has an EGM.md, which says what it offers and what must stay true. What they name is in the code.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import test from 'node:test';

const root = new URL('../../', import.meta.url).pathname;
const there = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], { cwd: root, encoding: 'utf8' }).split('\n').filter((file) => file && existsSync(join(root, file)));
const contracts = there.filter((file) => /(^|\/)EGM\.md$/.test(file));
const read = (file) => readFileSync(join(root, file), 'utf8');
const isFile = (file) => existsSync(join(root, file)) && statSync(join(root, file)).isFile();

/** `[file.rs: `name`, `other`; other.ts: `name`]`, as pairs of a file and a name in it. */
function named(contract, text) {
  const found = [];
  for (const [, inside] of text.matchAll(/\[([^[\]]*:[^[\]]*)\](?!\()/g)) {
    for (const part of inside.replaceAll(/\s+/g, ' ').split(/; ?/)) {
      const at = part.indexOf(':');
      if (at < 0) continue;
      const file = part.slice(0, at).trim();
      const names = [...part.slice(at + 1).matchAll(/`([^`]+)`/g)].map(([, name]) => name);
      const place = [join(dirname(contract), file), file, join(dirname(contract), 'src', file), join('.github/workflows', file)].find(isFile);
      found.push(...names.map((name) => ({ file, place, name })));
    }
  }
  return found;
}

/** `a.b` and `A::b` are there when `b` is. */
const has = (code, name) => code.includes(name) || code.includes(name.split(/[.:]+/).at(-1));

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
