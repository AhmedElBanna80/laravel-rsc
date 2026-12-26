// PROTOTYPE. Reads the props of every client component in components/*.tsx with
// the TypeScript compiler and writes client-props.json, the description the
// .rsx compiler checks against.
//
//   node tools/extract-props.mjs          write client-props.json
//   node tools/extract-props.mjs --print  also print a summary

import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as ts from 'typescript/sync';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const componentsDir = path.join(root, 'components');
const outFile = path.join(root, 'client-props.json');
const started = performance.now();

// The same hash is computed in Rust (compiler/src/props.rs) to detect a stale file.
function fnv1a64(bytes) {
  let hash = 0xcbf29ce484222325n;
  for (const byte of bytes) {
    hash ^= BigInt(byte);
    hash = (hash * 0x100000001b3n) & 0xffffffffffffffffn;
  }
  return hash.toString(16).padStart(16, '0');
}

const files = readdirSync(componentsDir)
  .filter((name) => /\.(tsx|jsx)$/.test(name))
  .sort()
  .map((name) => path.join(componentsDir, name));

const api = new ts.API({ cwd: root });
const program = api.createProgram(files, {
  jsx: ts.JsxEmit.ReactJSX,
  strict: true,
  module: ts.ModuleKind.ESNext,
  moduleResolution: ts.ModuleResolutionKind.Bundler,
  skipLibCheck: true,
  noEmit: true,
});
const checker = program.getProject().checker;
const F = ts.TypeFlags;

const NOT_SENDABLE = new Set(['Date', 'Map', 'Set', 'WeakMap', 'WeakSet', 'Promise', 'RegExp', 'Error']);
const pascal = (text) => text.charAt(0).toUpperCase() + text.slice(1);
const unsupported = (reason, text) => ({ kind: 'unsupported', reason, text });

/** Turn a TypeScript type into the small description the Rust side understands. */
function describe(type, nameHint, depth = 0) {
  const text = checker.typeToString(type);
  if (/^(React\.)?(ReactNode|ReactElement|JSX\.Element)\b/.test(text)) return { kind: 'node' };
  if (depth > 5) return { kind: 'json' };
  const flags = type.flags;

  if (flags & F.AnyOrUnknown) return { kind: 'json' };
  if (flags & F.StringLiteral) return { kind: 'strings', values: [type.value] };
  if (flags & F.String) return { kind: 'string' };
  if (flags & (F.Number | F.NumberLiteral)) return { kind: 'number' };
  if (flags & (F.Boolean | F.BooleanLiteral)) return { kind: 'boolean' };
  if (flags & (F.BigInt | F.BigIntLiteral)) return unsupported('a bigint', text);
  if (flags & (F.ESSymbol | F.UniqueESSymbol)) return unsupported('a symbol', text);

  if (flags & F.Union) {
    const members = type.getTypes();
    const hasNull = members.some((m) => m.flags & F.Null);
    const rest = members.filter((m) => !(m.flags & (F.Null | F.Undefined | F.Void)));
    let inner;
    if (rest.length === 0) inner = { kind: 'json' };
    else if (rest.every((m) => m.flags & F.BooleanLiteral)) inner = { kind: 'boolean' };
    else if (rest.every((m) => m.flags & F.StringLiteral)) inner = { kind: 'strings', values: rest.map((m) => m.value) };
    else if (rest.length === 1) inner = describe(rest[0], nameHint, depth + 1);
    else {
      const parts = rest.map((m) => describe(m, nameHint, depth + 1));
      const bad = parts.find((p) => p.kind === 'unsupported');
      // A mix such as `string | number`: any serializable value is accepted, unchecked.
      inner = bad ?? { kind: 'json' };
    }
    return hasNull && inner.kind !== 'unsupported' ? { kind: 'nullable', inner } : inner;
  }

  if (flags & F.Object) {
    if (checker.getSignaturesOfType(type, ts.SignatureKind.Call).length > 0) return unsupported('a function', text);
    if (checker.isArrayType(type)) {
      const item = describe(checker.getTypeArguments(type)[0], nameHint + 'Item', depth + 1);
      return item.kind === 'unsupported' ? item : { kind: 'array', item };
    }
    const symbolName = type.getSymbol()?.name;
    if (symbolName && NOT_SENDABLE.has(symbolName)) return unsupported(`a ${symbolName}`, text);
    const properties = checker.getPropertiesOfType(type);
    if (properties.length === 0) return { kind: 'json' }; // Record<string, T> and similar
    const fields = [];
    for (const property of properties) {
      const fieldType = describe(checker.getTypeOfSymbol(property), nameHint + pascal(property.name), depth + 1);
      const optional = (property.flags & ts.SymbolFlags.Optional) !== 0;
      if (fieldType.kind === 'unsupported') {
        if (optional) continue; // an optional callback inside an object is simply never sent
        return unsupported(`an object whose field \`${property.name}\` is ${fieldType.reason}`, text);
      }
      fields.push({ name: property.name, optional, type: fieldType });
    }
    // A named type keeps its name; an inline `{ ... }` is named after the component and prop.
    const name = /^[A-Za-z_]\w*$/.test(text) ? text : nameHint;
    return { kind: 'object', name, fields };
  }

  return unsupported('a type this prototype does not understand', text);
}

function describeComponent(file) {
  const name = path.basename(file).replace(/\.(tsx|jsx)$/, '');
  const moduleSymbol = checker.getSymbolOfSourceFile(file);
  let symbol = moduleSymbol && checker.getExportsOfModule(moduleSymbol).find((s) => s.name === 'default');
  if (!symbol) return [name, { error: 'it has no default export' }];
  if (symbol.flags & ts.SymbolFlags.Alias) symbol = checker.getAliasedSymbol(symbol);
  const signatures = checker.getSignaturesOfType(checker.getTypeOfSymbol(symbol), ts.SignatureKind.Call);
  if (signatures.length === 0) return [name, { error: 'its default export is not a function component' }];
  const parameters = signatures[0].getParameters();
  if (parameters.length === 0) return [name, { props: [] }];

  const props = checker.getPropertiesOfType(checker.getTypeOfSymbol(parameters[0])).map((property) => ({
    name: property.name,
    optional: (property.flags & ts.SymbolFlags.Optional) !== 0,
    type: describe(checker.getTypeOfSymbol(property), name + pascal(property.name)),
  }));
  return [name, { props }];
}

const components = Object.fromEntries(files.map(describeComponent));

// Every project file the program read, so a change to an imported type is noticed too.
const inputs = {};
for (const file of program.getSourceFileNames()) {
  const relative = path.relative(root, file);
  if (relative.startsWith('..') || relative.split(path.sep).includes('node_modules')) continue;
  inputs[relative.split(path.sep).join('/')] = fnv1a64(readFileSync(file));
}
api.close();

writeFileSync(outFile, JSON.stringify({ note: 'PROTOTYPE. Written by tools/extract-props.mjs. Do not edit.', inputs, components }, null, 2) + '\n');

const show = (type) =>
  type.kind === 'array' ? `${show(type.item)}[]`
  : type.kind === 'nullable' ? `${show(type.inner)} | null`
  : type.kind === 'strings' ? type.values.map((v) => JSON.stringify(v)).join(' | ')
  : type.kind === 'object' ? `${type.name} {${type.fields.map((f) => `${f.name}${f.optional ? '?' : ''}: ${show(f.type)}`).join('; ')}}`
  : type.kind === 'unsupported' ? `NOT SENDABLE (${type.reason})`
  : type.kind;

if (process.argv.includes('--print')) {
  for (const [name, component] of Object.entries(components)) {
    console.log(name + (component.error ? `: ERROR ${component.error}` : ''));
    for (const prop of component.props ?? []) console.log(`  ${prop.name}${prop.optional ? '?' : ''}: ${show(prop.type)}`);
  }
}
console.log(`client-props.json: ${Object.keys(components).length} components, ${Object.keys(inputs).length} input files, ${Math.round(performance.now() - started)} ms`);
