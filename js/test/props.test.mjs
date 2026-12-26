// The reader of client component props. Run with `npm test`.
import assert from 'node:assert/strict';
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import test, { after } from 'node:test';
import { fileURLToPath } from 'node:url';

const { describe, isWritten } = await import('../dist/props/reader.js');
const repository = fileURLToPath(new URL('../..', import.meta.url));

// In this repository, so that `react` is found.
const root = mkdtempSync(join(repository, 'target/props-'));
after(() => rmSync(root, { recursive: true }));
cpSync(join(repository, 'examples/venues/tsconfig.json'), join(root, 'tsconfig.json'));
const folder = join(root, 'js/components');

function read(files) {
  rmSync(join(root, 'js'), { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  for (const [name, code] of Object.entries(files)) writeFileSync(join(folder, name), code);
  const description = describe(root, folder);
  return { ...description, ...JSON.parse(description.text) };
}
const props = (type) => {
  const { components, errors } = read({ 'A.tsx': `import type * as React from 'react';\nexport default function A(props: ${type}) { return null; }` });
  assert.deepEqual(errors, []);
  return components.A.props ?? components.A;
};
const shape = (type) => props(`{ value: ${type} }`)[0].type;

for (const app of ['examples/venues', 'crates/inertia-rsc-build/tests/fixture']) {
  test(`client-props.json of ${app} is up to date`, () => {
    const description = describe(join(repository, app), join(repository, app, 'resources/js/components'));
    assert.deepEqual(description.errors, []);
    assert.ok(isWritten(description), `run \`npx inertia-rsc props\` in ${app}`);
  });
}

test('types', () => {
  const text = { kind: 'string' };
  assert.deepEqual(shape('string'), text);
  assert.deepEqual(shape('1 | 2'), { kind: 'number' });
  assert.deepEqual(shape("'a' | 'b' | null"), { kind: 'nullable', inner: { kind: 'strings', values: ['a', 'b'] } });
  assert.deepEqual(shape('string[] | undefined'), { kind: 'array', item: text });
  assert.deepEqual(shape('readonly string[]'), { kind: 'array', item: text });
  assert.deepEqual(shape('string | number'), { kind: 'json' });
  assert.deepEqual(shape('Record<string, number>'), { kind: 'json' });
  assert.deepEqual(shape('[number, string]'), { kind: 'json' });
  assert.deepEqual(shape('React.ReactNode'), { kind: 'node' });
  // Declared by a package: not something to write as a struct.
  assert.deepEqual(shape('React.CSSProperties'), { kind: 'json' });
  for (const type of ['Date', 'Map<string, string>', 'bigint', 'symbol', '{ at: Date }', '(() => void)[]', '() => string']) {
    assert.equal(shape(type).kind, 'unsupported', type);
  }
});

test('an optional function inside an object is left out', () => {
  assert.deepEqual(shape('{ id: number; onOpen?: () => void }').fields.map(({ name }) => name), ['id']);
});

test('functions that a Rust action can stand for', () => {
  assert.deepEqual(shape('(by: number, form: FormData, note?: string) => Promise<{ id: number }>'), {
    kind: 'function',
    params: [{ kind: 'number' }, { kind: 'form' }, { kind: 'nullable', inner: { kind: 'string' } }],
    result: { kind: 'json' },
  });
  for (const answer of ['void', 'Promise<void>', 'void | Promise<void>']) {
    assert.deepEqual(shape(`() => ${answer}`), { kind: 'function', params: [] }, answer);
  }
});

test('ways to write a component', () => {
  const { components, errors } = read({
    'Memo.tsx': "import { memo } from 'react';\nexport default memo(function Memo({ a }: { a: string }) { return <b>{a}</b>; });",
    'Typed.tsx': "import type { FC } from 'react';\nconst Typed: FC<{ a: string }> = ({ a }) => <b>{a}</b>;\nexport default Typed;",
    'Generic.tsx': 'export default function Generic<T extends string>({ a }: { a: T }) { return <b>{a}</b>; }',
    'Class.tsx': "import { Component } from 'react';\nexport default class Class extends Component<{ a: string }> { override render() { return this.props.a; } }",
    'Script.jsx': 'export default function Script({ a }) { return a; }',
    'None.tsx': 'export default function None() { return null; }',
    'Named.tsx': 'export function Named() { return null; }',
    'helpers.tsx': 'export const nothing = 1;',
  });
  assert.deepEqual(errors, []);
  assert.deepEqual(Object.keys(components), ['Class', 'Generic', 'Memo', 'Named', 'None', 'Script', 'Typed']);
  for (const name of ['Memo', 'Typed', 'Generic', 'Class']) {
    assert.deepEqual(components[name].props.find((prop) => prop.name === 'a'), { name: 'a', optional: false, type: { kind: 'string' } }, name);
  }
  assert.equal(components.Script.props[0].type.kind, 'json');
  assert.deepEqual(components.None.props, []);
  assert.match(components.Named.error, /no default export/);
});

test('two types with one name are an error for the component', () => {
  const { components } = read({
    'A.tsx': 'type Item = { id: number };\nexport default function A(props: { item: Item }) { return null; }',
    'B.tsx': 'type Item = { id: string };\nexport default function B(props: { item: Item }) { return null; }',
  });
  assert.match(components.B.error, /two different types that are both called `Item`/);
});

test('a TypeScript error is reported, and marks the component as not checked', () => {
  const { components, errors } = read({
    'A.tsx': "import type { save } from './missing';\nexport default function A(props: { save: typeof save }) { return null; }",
    'B.tsx': 'export default function B() { return null; }',
  });
  assert.match(errors[0], /A\.tsx.*TS2307/);
  assert.match(components.A.unchecked, /A\.tsx/);
  assert.equal(components.B.unchecked, undefined);
});

test('the build id follows the props, not the code', () => {
  const build = (code) => read({ 'A.tsx': `export default function A(props: { ${code}` }).build;
  assert.equal(build('a: string }) { return null; }'), build('a: string }) { return <b>x</b>; }'));
  assert.notEqual(build('a: string }) { return null; }'), build('a: number }) { return null; }'));
});

test('line endings do not matter, as in manifest.rs', () => {
  const { inputs } = read({ 'A.tsx': '\u00e9\n' });
  assert.equal(inputs['components/A.tsx'], '5feb2d1c1dfb0cb1');
  assert.equal(read({ 'A.tsx': '\u00e9\r\n' }).inputs['components/A.tsx'], '5feb2d1c1dfb0cb1');
});
