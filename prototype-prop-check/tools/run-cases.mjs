// PROTOTYPE. Builds each deliberately wrong .rsx file in example/cases and
// checks that the build rejects it, with a message that names the problem and
// the right line. Then checks that a changed .tsx file is noticed.

import { spawnSync } from 'node:child_process';
import { appendFileSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const VERBOSE = process.argv.includes('--verbose');
const MISTAKE_LINE = 6;

// stage: who must catch it. "rsx" = the .rsx compiler, before Rust runs (the
// message names the .rsx file). "rust" = the Rust compiler (the message names
// the generated file, same line number).
const cases = [
  ['wrong-name', 'rsx', ['<FavoriteButton> has no prop `title`', 'Its props are: name: string']],
  ['missing-prop', 'rsx', ['<FavoriteButton> is missing its required prop `name`']],
  ['wrong-type', 'rust', ['`u32` cannot be passed to a client component prop of TypeScript type', 'ts::string']],
  ['flag-for-text', 'rust', ['`bool` cannot be passed to a client component prop of TypeScript type', 'ts::string']],
  ['option-for-required', 'rust', ['`Option<std::string::String>` cannot be passed to a client component prop of TypeScript type', 'ts::string']],
  ['wrong-item-type', 'rust', ['cannot be passed to a client component prop of TypeScript type', 'number']],
  ['wrong-type-optional', 'rust', ['`&str` cannot be passed to a client component prop of TypeScript type', 'number']],
  ['text-not-allowed', 'rsx', ['prop `tone` of <Badge> must be one of "info" | "warning", not "danger"']],
  ['callback-required', 'rsx', ['<SortMenu> cannot be used in an .rsx file', 'required prop `onChange` is a function']],
  ['callback-passed', 'rsx', ['prop `onClose` of <Dialog> is a function, which cannot be sent']],
  ['children-not-taken', 'rsx', ['<FavoriteButton> does not take children']],
  ['children-missing', 'rsx', ['<Dialog> is missing its required prop `children`']],
  ['object-unknown-field', 'rust', ['no field named `title`']],
  ['object-missing-field', 'rust', ['missing field `tags`']],
  ['object-wrong-field-type', 'rust', ['cannot be passed to a client component prop of TypeScript type', 'number']],
  ['not-serializable', 'rust', ['Secret', 'Serialize']],
  // EXPERIMENT (struct copy): an existing Rust struct is passed as it is.
  ['struct-missing-field', 'rust', ['no field `tags`']],
  ['struct-wrong-field-type', 'rust', ['`std::string::String` cannot be passed to a client component prop of TypeScript type', 'number', 'VenueSummary::id']],
  ['struct-nested-wrong-type', 'rust', ['`u32` cannot be passed to a client component prop of TypeScript type', 'Address::postal_code']],
  ['struct-list-wrong-item', 'rust', ['`u32` cannot be passed to a client component prop of TypeScript type', 'VenueSummary::name']],
  ['struct-plain-for-optional', 'rust', ['must be passed as an `Option`']],
];

const results = [];
const check = (name, pass, detail = '') => {
  results.push({ name, pass });
  console.log(`${pass ? 'PASS' : 'FAIL'}  ${name}${detail ? `  (${detail})` : ''}`);
};

function build(env = {}) {
  const run = spawnSync('cargo', ['check', '-p', 'prop-check-example', '--color', 'never'], { cwd: root, env: { ...process.env, ...env }, encoding: 'utf8' });
  return { ok: run.status === 0, output: run.stderr + run.stdout };
}
function firstError(output) {
  const lines = output.split('\n');
  const line = lines.find((l) => /pages\.rsx:\d+:\d+: |out of date/.test(l)) ?? lines.find((l) => /^error(\[|:)/.test(l)) ?? '';
  return line.trim().replace(root + '/', '').slice(0, 190);
}

console.log('\nEach wrong file must be rejected');
for (const [name, stage, expected] of cases) {
  const { ok, output } = build({ RSX_DIR: `cases/${name}` });
  const location = stage === 'rsx' ? new RegExp(`cases/${name}/pages\\.rsx:${MISTAKE_LINE}:\\d+: `) : new RegExp(`out/pages\\.rs:${MISTAKE_LINE}:\\d+`);
  const missing = expected.filter((text) => !output.includes(text));
  const pass = !ok && missing.length === 0 && location.test(output);
  const why = ok ? 'the build succeeded' : missing.length ? `message lacks: ${missing[0]}` : !location.test(output) ? `no line ${MISTAKE_LINE} in the ${stage === 'rsx' ? '.rsx' : 'generated'} file` : '';
  check(`${name}: caught by ${stage === 'rsx' ? 'the .rsx compiler' : 'the Rust compiler'}, line ${MISTAKE_LINE}`, pass, pass ? firstError(output) : why);
  if (VERBOSE || !pass) console.log(output.split('\n').filter((l) => !/^\s*(Compiling|Checking|Blocking|Finished)/.test(l)).slice(0, 30).map((l) => '      ' + l).join('\n'));
}

console.log('\nA changed .tsx file must be noticed');
function withChange(file, change, restore, name, expected) {
  const full = path.join(root, file);
  const before = restore === 'delete' ? null : readFileSync(full);
  try {
    change(full);
    const { ok, output } = build();
    check(name, !ok && output.includes(expected), firstError(output));
    if (VERBOSE) console.log('      ' + firstError(output));
  } finally {
    if (before === null) rmSync(full, { force: true });
    else writeFileSync(full, before);
  }
}
withChange('components/Tag.tsx', (f) => appendFileSync(f, '\n// changed\n'), 'restore', 'a component file changed after the description was written', 'client-props.json is out of date: components/Tag.tsx has changed');
withChange('components/types.ts', (f) => appendFileSync(f, '\nexport type Extra = number;\n'), 'restore', 'a type file that a component imports changed', 'client-props.json is out of date: components/types.ts has changed');
withChange('components/Brand.tsx', (f) => writeFileSync(f, 'export default function Brand() { return null; }\n'), 'delete', 'a new component file was added', 'client-props.json is out of date: components/Brand.tsx is new');

const again = build();
check('after the files are restored, the correct page builds again', again.ok, again.ok ? '' : firstError(again.output));

const failed = results.filter((r) => !r.pass);
console.log(`\n${results.length - failed.length} of ${results.length} checks passed`);
process.exit(failed.length ? 1 : 0);
