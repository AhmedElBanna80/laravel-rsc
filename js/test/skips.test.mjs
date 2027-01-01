// A test that skips itself looks like one that passes. Each that does is named here, with its reason.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const ALLOWED = {
  'crates/inertia-rsc/tests/measure_cache.rs': 'a measurement',
  'crates/inertia-rsc/tests/measure_encoder.rs': 'a measurement',
  'js/test/analyzer-process.test.mjs': 'on Windows only: its stand-in for rust-analyzer is a script',
  'js/test/serve-rust.test.mjs': 'on Windows only: its stand-in for cargo is a script',
  'js/test/quick-markup.test.mjs': 'on Windows only: its stand-in for the build script is a script',
  'js/test/serve-rust-slowly.test.mjs': 'as the one before it',
  'js/test/analyzer.test.mjs': 'without rust-analyzer on the computer; CI has it, and fails there',
  'examples/gallery/e2e/parts.mjs': 'in old browsers: they do not know types of a change of page',
  'examples/teams/e2e/live.mjs': 'in old browsers: Playwright cannot cut a connection there',
  'examples/venues/e2e/support.mjs': 'says which browser is an old one',
  'examples/venues/run.sh': 'as the next one',
  'examples/venues/e2e/hydration.mjs': 'in development: there Vite makes the HTML, and no process of Node can be stopped',
};
const IN_RUST = /#\[ignore|not tested/i;
const IN_SCRIPTS = /\bskip: |\b(test|it|describe)\.(skip|todo)\b|\bSKIP_[A-Z]|not tested|\bBROWSER === undefined|\bisOldest\b/;

const root = new URL('../../', import.meta.url);
const files = execFileSync('git', ['ls-files', 'crates', 'js/test', 'tests', 'examples'], { cwd: root, encoding: 'utf8' }).split('\n');
const tests = files.filter((file) => /\.(rs|mjs|sh)$/.test(file) && file !== 'js/test/skips.test.mjs');

test('no test skips itself without a word', () => {
  const skipping = tests.filter((file) => {
    const source = readFileSync(new URL(file, root), 'utf8');
    return (file.endsWith('.rs') ? IN_RUST : IN_SCRIPTS).test(source);
  });
  assert.deepEqual(skipping.sort(), Object.keys(ALLOWED).sort(), 'make it run everywhere, or name it here with a reason');
});

test('it would have seen the one that was there', () => {
  assert.match('println!("Not tested: a Node process runs on this computer.");', IN_RUST);
  assert.match('if (process.env.BROWSER === undefined) {', IN_SCRIPTS); // CI always names the browser.
});
