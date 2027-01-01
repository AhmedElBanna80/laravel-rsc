// The Vite plugin's `serve`: what is built, and what is shown when that fails.
import assert from 'node:assert/strict';
import test from 'node:test';

import { buildCommand, firstError, isRustFile, warningsIn } from '../dist/rust.js';

const root = new URL('../../examples/movies', import.meta.url).pathname;

test('the build has the options of the command', () => {
  assert.deepEqual(buildCommand('cargo run  -p shop --release -- serve --port 1'), ['cargo', 'build', '-p', 'shop', '--release']);
  assert.deepEqual(buildCommand('cargo run'), ['cargo', 'build']);
  assert.throws(() => buildCommand('./shop serve'), /must start with `cargo run`/);
});

test('only files that the build reads', () => {
  const props = '/app/resources/js/client-props.json';
  const reads = (path) => isRustFile(path, '/app', props);
  for (const path of ['resources/rsx/a/b.rsx', 'resources/rsx/guide.mdx', 'src/main.rs', 'build.rs', 'Cargo.toml', 'resources/js/client-props.json']) assert.ok(reads(`/app/${path}`), path);
  for (const path of ['/app/target/debug/build/x/out/rsx/a.rs', '/app/resources/js/app.tsx', '/app/node_modules/x/a.rs', '/other/a.rs']) assert.ok(!reads(path), path);
});

test('the first error, in the file it was written in', () => {
  const output = `warning: unused\n --> a.rs:1:1\n\nerror[E0425]: no \`x\`\n   --> ${root}/target/out/rsx/pages.rs:11:97\n    |\n11  | x\n\nerror: aborting`;
  assert.equal(firstError(output, root), 'error[E0425]: no `x`\n   --> resources/rsx/pages.rsx:11\n    |\n11  | x');
  assert.match(firstError('error: e\n --> /t/out/rsx/gone.rs:1:2', root), /out\/rsx\/gone\.rs:1:2/);
  const gallery = new URL('../../examples/gallery', import.meta.url).pathname;
  assert.match(firstError('error: e\n --> /t/out/rsx/guide.rs:3:2', gallery), /--> resources\/rsx\/guide\.mdx:3/);
  assert.equal(firstError('killed\n', root), 'killed');
});

test('the warnings of a build that succeeded, without what cargo does', () => {
  const output = '   Compiling app v1 (/a)\nwarning: app@1: resources/rsx/a.rsx:3:5: <img> has no `alt`\nwarning: unused variable: `x`\n --> src/a.rs:1:2\n  |\n1 |     let x = 1;\n  |\n  = note: on by default\n\n    Finished `dev` profile in 1s\n';
  assert.equal(warningsIn(output), 'warning: app@1: resources/rsx/a.rsx:3:5: <img> has no `alt`\nwarning: unused variable: `x`\n --> src/a.rs:1:2\n  |\n1 |     let x = 1;\n  |\n  = note: on by default');
  assert.equal(warningsIn('    Finished `dev` profile in 1s\n'), '');
});
