// scripts/checks-can-fail.mjs runs each week. This tells at once when the code or a check that it names has changed.
import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

import { PIECES } from '../../scripts/checks-can-fail.mjs';

const root = new URL('../../', import.meta.url);
const read = (path) => readFileSync(new URL(path, root), 'utf8');

for (const { without, file, from, to, app, suites, check } of PIECES) {
  test(`without ${without}`, () => {
    assert.equal(read(file).split(from).length, 2, `${file} has this exactly once: ${from}`);
    assert.notEqual(from, to);
    assert.ok(existsSync(new URL(`examples/${app}/run.sh`, root)));
    const folder = `examples/${app}/e2e/`;
    const files = suites ? [`${suites}.mjs`] : readdirSync(new URL(folder, root));
    assert.ok(files.some((name) => read(folder + name).includes(`check('${check}`)), `a check of ${app} starts with: ${check}`);
  });
}

test('the weekly job runs every app that is named', () => {
  const [, apps] = /checks:[\s\S]*?app: \[([^\]]+)\]/.exec(read('.github/workflows/versions.yml'));
  assert.deepEqual(apps.split(', ').sort(), [...new Set(PIECES.map(({ app }) => app))].sort());
});
