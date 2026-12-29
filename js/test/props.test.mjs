// The reader of client component props. Run with `npm test`.
import assert from 'node:assert/strict';
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import test, { after } from 'node:test';
import { fileURLToPath } from 'node:url';

const { describe, isWritten } = await import('../dist/props/reader.js');
const repository = fileURLToPath(new URL('../..', import.meta.url));

// In this repository, so that `react` is found.
mkdirSync(join(repository, 'target'), { recursive: true });
const root = mkdtempSync(join(repository, 'target/props-'));
after(() => rmSync(root, { recursive: true }));
cpSync(join(repository, 'examples/venues/tsconfig.json'), join(root, 'tsconfig.json'));
const folder = join(root, 'js/components');

function read(files) {
  rmSync(join(root, 'js'), { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  for (const [name, code] of Object.entries(files)) {
    mkdirSync(join(folder, name, '..'), { recursive: true });
    writeFileSync(join(folder, name), code);
  }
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

test('an object is never sent whole because of one difficult field', () => {
  // `json` would write out the whole Rust struct, with its private fields.
  const venue = '{ id: number; name: string; secret: string }';
  const names = (type) => shape(type).fields?.map(({ name }) => name);
  assert.deepEqual(names(`Pick<${venue}, 'id' | 'name'>`), ['id', 'name']);
  assert.deepEqual(names(`Omit<${venue}, 'secret'>`), ['id', 'name']);
  assert.deepEqual(names(`Readonly<${venue}>`), ['id', 'name', 'secret']);
  assert.deepEqual(names(`${venue} & { extra: number }`), ['id', 'name', 'secret', 'extra']);
  for (const field of ["'aria-label': string", "'aria-label'?: string", 'self: string', 'at?: Date', 'userId: number; user_id: number']) {
    assert.equal(shape(`{ id: number; ${field} }`).kind, 'unsupported', field);
  }
});

test('a type that contains itself is refused, with a way out', () => {
  const { components } = read({ 'A.tsx': 'type Tree = { id: number; children: Tree[] };\nexport default function A(props: { tree: Tree }) { return null; }' });
  assert.match(components.A.props[0].type.reason, /contains itself.*`unknown`/);
});

test('an inline object is named after its prop, in a way that Rust allows', () => {
  assert.equal(props("{ 'data-config': { a: number } }")[0].type.name, 'ADataConfig');
});

test('texts and numbers with extras', () => {
  assert.deepEqual(shape("number & { __brand: 'Id' }"), { kind: 'number' });
  assert.deepEqual(shape("'a' | (string & {})"), { kind: 'string' });
});

test('lists of nodes, and functions that make nodes', () => {
  assert.deepEqual(shape('React.ReactNode[]'), { kind: 'array', item: { kind: 'node' } });
  assert.deepEqual(shape('React.ReactElement | null'), { kind: 'nullable', inner: { kind: 'node' } });
  for (const type of ['() => React.ReactNode', '() => boolean', '() => string | undefined', '() => 1 | 2']) {
    assert.equal(shape(type).kind, 'unsupported', type);
  }
  assert.equal(shape('() => string | Promise<string>').kind, 'function');
});

test('functions with any number of arguments', () => {
  const number = { kind: 'nullable', inner: { kind: 'number' } };
  assert.deepEqual(shape('(a: string, ...ids: number[]) => void').params, [{ kind: 'string' }, number, number, number, number, number]);
});

test('an object that an action answers may be null', () => {
  assert.deepEqual(shape('() => Promise<{ id: number } | null>').result, {
    kind: 'nullable',
    inner: { kind: 'object', name: 'AValueResult', fields: [{ name: 'id', optional: false, type: { kind: 'number' } }] },
  });
});

test('a component that is there twice, and settings that leave out .jsx', () => {
  const code = 'export default function A() { return null; }';
  const { components, inputs } = read({ 'A.tsx': code, 'A.jsx': code });
  assert.match(components.A.error, /A\.jsx and A\.tsx/);
  assert.ok('components/A.jsx' in inputs && 'components/A.tsx' in inputs && '../tsconfig.json' in inputs);
});

test('components in folders', () => {
  const code = 'export default function A() { return null; }';
  const { components, inputs } = read({ 'venues/parts/A.tsx': code, '_drafts/B.tsx': code, 'C.tsx': code });
  assert.deepEqual(Object.keys(components).sort(), ['A', 'C']);
  assert.ok('components/venues/parts/A.tsx' in inputs);
  assert.match(read({ 'a/A.tsx': code, 'b/A.tsx': code }).components.A.error, /a\/A\.tsx and b\/A\.tsx/);
});

test('promises that a component reads with `use`', () => {
  const number = { kind: 'number' };
  assert.deepEqual(shape('Promise<number>'), { kind: 'promise', value: number });
  assert.deepEqual(shape('Promise<number | null>'), { kind: 'promise', value: { kind: 'nullable', inner: number } });
  assert.deepEqual(shape('Promise<number> | null'), { kind: 'nullable', inner: { kind: 'promise', value: number } });
  assert.deepEqual(shape('Promise<React.ReactNode>'), { kind: 'promise', value: { kind: 'node' } });
  assert.equal(shape('Promise<{ id: number }[]>').value.item.name, 'AValueItem');
  assert.match(shape('Promise<Date>').reason, /^a Promise of a Date$/);
  assert.match(shape('Promise<() => void>').reason, /a Promise of a function/);
  // Only a prop itself can be one.
  assert.match(shape('{ at: Promise<number> }').reason, /field `at` is a Promise/);
  assert.match(shape('Promise<number>[]').reason, /a Promise/);
});

test('functions that a Rust action can stand for', () => {
  assert.deepEqual(shape('(by: number, form: FormData, note?: string) => Promise<{ id: number }>'), {
    kind: 'function',
    params: [{ kind: 'number' }, { kind: 'form' }, { kind: 'nullable', inner: { kind: 'string' } }],
    result: { kind: 'object', name: 'AValueResult', fields: [{ name: 'id', optional: false, type: { kind: 'number' } }] },
  });
  // What Rust cannot be compared with stays unchecked, also inside an object.
  assert.deepEqual(shape("(note: { tone: 'a' | 'b'; at?: string | number; by: string | null }) => void").params[0].fields, [
    { name: 'tone', optional: false, type: { kind: 'strings', values: ['a', 'b'] } },
    { name: 'at', optional: true, type: { kind: 'json' } },
    { name: 'by', optional: false, type: { kind: 'nullable', inner: { kind: 'string' } } },
  ]);
  assert.equal(shape('(note: { body: string | undefined }) => void').params[0].fields[0].optional, true);
  assert.deepEqual(shape('(note: { at: Date }) => void').params, [{ kind: 'json' }]);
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
