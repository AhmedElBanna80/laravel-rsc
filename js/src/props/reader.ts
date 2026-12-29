// Reads the props of every client component with TypeScript and writes them to
// client-props.json, next to the components' folder. The Rust build checks what
// `.rsx` files pass against that file, and stops when it is out of date.

import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, parse, relative, resolve, sep } from 'node:path';

import * as ts from 'typescript/sync';

/** The vocabulary that `crates/inertia-rsc-build/src/manifest.rs` reads. */
type Shape =
  | { kind: 'string' | 'number' | 'boolean' | 'node' | 'form' }
  /** Not checked, except that it can be sent. */
  | { kind: 'json' }
  | { kind: 'strings'; values: string[] }
  | { kind: 'array'; item: Shape }
  | { kind: 'nullable'; inner: Shape }
  | { kind: 'object'; name: string; fields: Prop[] }
  /** A Rust action can be passed. No `result`: whatever it answers is fine. */
  | { kind: 'function'; params: Shape[]; result?: Shape }
  /** Of a prop itself. The component reads it with `use`. */
  | { kind: 'promise'; value: Shape }
  | { kind: 'unsupported'; reason: string };
type Prop = { name: string; optional: boolean; type: Shape };
/** `unchecked`: TypeScript finds an error in the file, so its types cannot be trusted. */
type Component = { props?: Prop[]; error?: string; unchecked?: string };

export type Description = {
  /** Path and content of client-props.json. */
  file: string;
  text: string;
  /** Identifies the components and their props. */
  build: string;
  /** Every file it was read from. */
  inputs: string[];
  /** What TypeScript reports in the client components. */
  errors: string[];
};

/**
 * The app's addresses, which a test writes from the routes. That test needs a build, and a build needs these props, so a new
 * page must not make them out of date.
 */
const ADDRESSES = /[\\/]server[\\/]app-routes\.d\.ts$/;
const FORMAT = 1;

/** Classes whose content would be lost on the way to the browser. */
const NOT_SENDABLE = new Set(['Date', 'Map', 'Set', 'WeakMap', 'WeakSet', 'Promise', 'RegExp', 'Error', 'FormData', 'File', 'Blob', 'URL', 'URLSearchParams', 'Uint8Array', 'ArrayBuffer']);

/** `SearchBox` for `SearchBox.tsx`. Nothing for a file that cannot be a tag in `.rsx`. */
export function componentName(file: string): string | undefined {
  const { name, ext } = parse(file);
  return /^\.[tj]sx$/.test(ext) && /^[A-Z][A-Za-z0-9_]*$/.test(name) ? name : undefined;
}

/** The client components in a folder and the folders in it: name and path. */
export function componentFiles(folder: string): Map<string, string> {
  const files = new Map<string, string>();
  for (const file of allFiles(folder)) files.set(componentName(file)!, join(folder, file));
  return files;
}

/**
 * Every file in the folder that is a client component, also two of one name. Folders
 * whose name starts with `_` or `.` are left alone. `lib.rs` finds the same ones.
 */
export function allFiles(folder: string): string[] {
  if (!existsSync(folder)) return [];
  const files = readdirSync(folder, { recursive: true }) as string[];
  return files.filter((file) => isClientFile(file)).sort();
}

/** `file` is a path from the components' folder. */
export const isClientFile = (file: string): boolean =>
  componentName(file) !== undefined && !parse(file).dir.split(/[\\/]/).some((part) => /^[._]/.test(part));

/** The app's tsconfig.json and the files it extends, except those of packages. */
function settings(file: string, api: ts.API): string[] {
  if (!existsSync(file)) return [];
  const { extends: parents = [] } = (api.readConfigFile(file).config ?? {}) as { extends?: string | string[] };
  const own = [parents].flat().filter((parent) => parent.startsWith('.'));
  return [file, ...own.flatMap((parent) => settings(resolve(dirname(file), parent.endsWith('.json') ? parent : `${parent}.json`), api))];
}

/** Read the components in `folder`, with the settings of the app's tsconfig.json. */
export function describe(root: string, folder: string): Description {
  const files = componentFiles(folder);
  const file = join(dirname(folder), 'client-props.json');
  const api = new ts.API({ cwd: root });
  try {
    const config = resolve(root, 'tsconfig.json');
    const app = existsSync(config) ? api.parseConfigFile(config) : undefined;
    const declarations = (app?.fileNames ?? []).filter((name) => name.endsWith('.d.ts') && !ADDRESSES.test(name));
    const program = api.createProgram([...files.values(), ...declarations], {
      jsx: ts.JsxEmit.ReactJSX,
      module: ts.ModuleKind.ESNext,
      moduleResolution: ts.ModuleResolutionKind.Bundler,
      skipLibCheck: true,
      ...app?.options,
      allowJs: true,
      // Without it, `null` and optional props cannot be told from the rest.
      strictNullChecks: true,
      noEmit: true,
    });
    const reader = new Reader(program);
    const components: Record<string, Component> = {};
    const errors: string[] = [];
    const present = allFiles(folder);
    for (const [name, path] of files) {
      const found = [...program.getSyntacticDiagnostics(path), ...program.getSemanticDiagnostics(path)];
      const component = reader.component(name, path);
      const twins = present.filter((other) => componentName(other) === name);
      if (twins.length > 1) component.error = `there are two files for it, ${twins.join(' and ')}`;
      if (found.length > 0) {
        const report = ts.formatDiagnostics(found, program).trim();
        errors.push(report);
        component.unchecked = report.split('\n')[0]!;
      }
      components[name] = component;
    }
    const read = program.getSourceFileNames().filter((path) => !/[\\/]node_modules[\\/]/.test(path) && !program.isSourceFileDefaultLibrary(program.getSourceFile(path)!));
    const inputs = [...new Set([...read, ...present.map((name) => join(folder, name)), ...settings(config, api)])];
    const hashes: Record<string, string> = {};
    for (const path of inputs) {
      hashes[relative(dirname(file), path).split(sep).join('/')] = hash(readFileSync(path, 'utf8').replaceAll('\r\n', '\n'));
    }
    const build = hash(JSON.stringify(components));
    const note = 'Written by inertia-rsc from the client components. Commit it. Do not edit.';
    const sorted = Object.fromEntries(Object.entries(hashes).sort(([a], [b]) => (a < b ? -1 : 1)));
    const text = JSON.stringify({ note, format: FORMAT, build, inputs: sorted, components }, null, 2) + '\n';
    return { file, text, build, inputs, errors };
  } finally {
    api.close();
  }
}

/** Does the file on disk say the same? */
export function isWritten({ file, text }: Description): boolean {
  return existsSync(file) && readFileSync(file, 'utf8').replaceAll('\r\n', '\n') === text;
}

export function write(description: Description): void {
  if (!isWritten(description)) writeFileSync(description.file, description.text);
}

/** FNV-1a, as in `manifest.rs`. */
function hash(text: string): string {
  let hash = 0xcbf29ce484222325n;
  for (const byte of new TextEncoder().encode(text)) {
    hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  }
  return hash.toString(16).padStart(16, '0');
}

/** `DataConfig` for `data-config`. */
const pascal = (text: string) =>
  text
    .split(/\W+/)
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join('');
/** Words that cannot name a Rust field, not even as `r#self`. */
const NOT_IN_RUST = new Set(['self', 'super', 'crate']);
/** The most arguments an action has. */
const MOST_ARGUMENTS = 6;
const unsupported = (reason: string): Shape => ({ kind: 'unsupported', reason });
const F = ts.TypeFlags;

class Reader {
  readonly #checker: ts.Checker;
  /** The objects seen, by name: Rust gets one type for each. */
  readonly #objects = new Map<string, string>();

  /** The objects around the one being read. */
  readonly #around: number[] = [];

  constructor(program: ts.Program) {
    this.#checker = program.getProject().checker;
  }

  component(name: string, file: string): Component {
    const checker = this.#checker;
    const module = checker.getSymbolOfSourceFile(file);
    let symbol = module && checker.getExportsOfModule(module).find((symbol) => symbol.name === 'default');
    if (!symbol) return { error: 'its file has no default export' };
    if (symbol.flags & ts.SymbolFlags.Alias) symbol = checker.getAliasedSymbol(symbol);
    const type = checker.getTypeOfSymbol(symbol);
    const signature =
      checker.getSignaturesOfType(type, ts.SignatureKind.Call)[0] ?? checker.getSignaturesOfType(type, ts.SignatureKind.Construct)[0];
    if (!signature) return { error: 'its default export is not a component' };
    const parameter = signature.getParameters()[0];
    if (!parameter) return { props: [] };
    try {
      return { props: this.#properties(checker.getTypeOfSymbol(parameter), name, 0) };
    } catch (error) {
      if (error instanceof Clash) return { error: error.message };
      throw error;
    }
  }

  #properties(type: ts.Type, owner: string, depth: number): Prop[] {
    return this.#checker.getPropertiesOfType(type).map((property) => {
      const of = this.#checker.getTypeOfSymbol(property);
      // JSON has no `undefined`: such a field of an object is left out.
      const absent = depth > 0 && of.flags & F.Union && (of as ts.UnionType).getTypes().some((member) => member.flags & F.Undefined);
      return {
        name: property.name,
        optional: (property.flags & ts.SymbolFlags.Optional) !== 0 || Boolean(absent),
        type: this.#shape(of, owner + pascal(property.name), depth),
      };
    });
  }

  #shape(type: ts.Type, name: string, depth: number): Shape {
    const checker = this.#checker;
    const text = checker.typeToString(type);
    const { flags } = type;
    if (isNode(type, text)) return { kind: 'node' };
    if (depth > 12) return unsupported(CONTAINS_ITSELF);
    if (flags & F.AnyOrUnknown) return { kind: 'json' };
    if (flags & F.StringLiteral) return { kind: 'strings', values: [String((type as unknown as { value: unknown }).value)] };
    if (flags & (F.String | F.TemplateLiteral)) return { kind: 'string' };
    if (flags & (F.Number | F.NumberLiteral)) return { kind: 'number' };
    if (flags & (F.Boolean | F.BooleanLiteral)) return { kind: 'boolean' };
    if (flags & (F.BigInt | F.BigIntLiteral)) return unsupported('a bigint');
    if (flags & (F.ESSymbol | F.UniqueESSymbol)) return unsupported('a symbol');
    if (flags & F.Union) return this.#union(type as ts.UnionType, name, depth);
    if (flags & F.TypeParameter) {
      const constraint = checker.getBaseConstraintOfType(type);
      return constraint && constraint !== type ? this.#shape(constraint, name, depth + 1) : { kind: 'json' };
    }
    if (flags & F.Intersection) {
      // A text or number with a mark: `number & { __brand: 'Id' }`.
      const basic = (type as ts.IntersectionType).getTypes().find((member) => member.flags & (F.String | F.Number | F.StringLiteral | F.NumberLiteral));
      if (basic) return this.#shape(basic, name, depth);
    }
    if (flags & (F.Object | F.Intersection)) return this.#object(type, text, name, depth);
    return { kind: 'json' };
  }

  #union(type: ts.UnionType, name: string, depth: number): Shape {
    const members = type.getTypes();
    const all = members.filter((member) => !(member.flags & (F.Null | F.Undefined | F.Void)));
    const every = (flag: ts.TypeFlags) => all.length > 0 && all.every((member) => member.flags & flag);
    let inner: Shape;
    if (every(F.BooleanLiteral)) inner = { kind: 'boolean' };
    else if (every(F.NumberLiteral)) inner = { kind: 'number' };
    else if (every(F.StringLiteral)) inner = { kind: 'strings', values: all.map((member) => String((member as unknown as { value: unknown }).value)) };
    else if (all.length === 1) inner = this.#shape(all[0]!, name, depth);
    else {
      const shapes = all.map((member) => this.#shape(member, name, depth + 1));
      const is = (...kinds: Shape['kind'][]) => shapes.every(({ kind }) => kinds.includes(kind));
      if (is('string', 'strings')) inner = { kind: 'string' };
      else if (is('node')) inner = { kind: 'node' };
      // Another mix, such as `string | number`, is not checked.
      else inner = shapes.find(({ kind }) => kind === 'unsupported') ?? { kind: 'json' };
    }
    const nullable = members.some((member) => member.flags & F.Null) && inner.kind !== 'unsupported';
    return nullable ? { kind: 'nullable', inner } : inner;
  }

  #object(type: ts.Type, text: string, name: string, depth: number): Shape {
    const checker = this.#checker;
    const signatures = checker.getSignaturesOfType(type, ts.SignatureKind.Call);
    if (signatures.length > 0) return this.#function(signatures[0]!, name, depth);
    if (checker.isArrayType(type)) {
      const item = this.#shape(checker.getTypeArguments(type as ts.TypeReference)[0]!, `${name}Item`, depth + 1);
      if (item.kind === 'function') return unsupported('a list of functions');
      return item.kind === 'unsupported' ? item : { kind: 'array', item };
    }
    if (checker.isArrayLikeType(type)) return { kind: 'json' }; // A tuple.
    const symbol = type.getSymbol();
    if (symbol?.name === 'Promise' && depth === 0) {
      // Awaiting it would take `ReactNode` apart.
      const given = checker.getTypeArguments(type as ts.TypeReference)[0];
      const node = given && isNode(given, checker.typeToString(given));
      const value = this.#shape(node ? given : (checker.getAwaitedType(type) ?? type), name, 1);
      if (value.kind === 'function') return unsupported('a Promise of a function');
      return value.kind === 'unsupported' ? unsupported(`a Promise of ${value.reason}`) : { kind: 'promise', value };
    }
    if (symbol && NOT_SENDABLE.has(symbol.name)) return unsupported(`a ${symbol.name}`);
    // The shape of a type from a package, such as `CSSProperties`, is not
    // something that an app writes as a struct.
    // (`Pick<Venue, 'id'>` is one of the app's own, although TypeScript declares `Pick`.)
    if (symbol?.name !== '__type' && symbol?.declarations.some(({ path }) => /[\\/]node_modules[\\/]/.test(path))) return { kind: 'json' };
    if (this.#around.includes(type.id)) return unsupported(CONTAINS_ITSELF);
    this.#around.push(type.id);
    const properties = this.#properties(type, name, depth + 1);
    this.#around.pop();
    if (properties.length === 0) return { kind: 'json' }; // `Record<string, T>`
    // From here on it is never `json`: that would send all fields of a struct,
    // also those that the component does not declare.
    const fields: Prop[] = [];
    const inRust = new Set<string>();
    for (const field of properties) {
      if (field.type.kind === 'function') {
        if (field.optional) continue; // For other client components.
        return unsupported(`an object whose field \`${field.name}\` is a function`);
      }
      if (field.type.kind === 'unsupported') {
        const { reason } = field.type;
        return unsupported(reason === CONTAINS_ITSELF ? reason : `an object whose field \`${field.name}\` is ${reason}`);
      }
      const rust = field.name.replaceAll('_', '').toLowerCase();
      if (!/^[A-Za-z_]\w*$/.test(field.name) || NOT_IN_RUST.has(field.name) || inRust.has(rust)) {
        return unsupported(`an object whose field \`${field.name}\` has no name of its own in a Rust struct`);
      }
      inRust.add(rust);
      fields.push(field);
    }
    const own = /^[A-Z]\w*$/.test(text) && text !== 'Self' ? text : name;
    const shape = JSON.stringify(fields);
    const before = this.#objects.get(own) ?? shape;
    if (before !== shape) throw new Clash(own);
    this.#objects.set(own, shape);
    return { kind: 'object', name: own, fields };
  }

  #function(signature: ts.Signature, name: string, depth: number): Shape {
    const checker = this.#checker;
    const answer = checker.getReturnTypeOfSignature(signature);
    const awaited = checker.getAwaitedType(answer) ?? answer;
    const nothing = (type: ts.Type) => (type.flags & (F.Void | F.Undefined | F.AnyOrUnknown)) !== 0;
    const parts = answer.flags & F.Union ? (answer as ts.UnionType).getTypes() : [answer];
    // `void`, or something to wait for. `() => boolean` would get a Promise,
    // which is always true.
    const waits = parts.some((part) => part.flags & (F.Void | F.AnyOrUnknown) || (parts.length === 1 && nothing(part)) || (checker.getAwaitedType(part) ?? part).id !== part.id);
    if (!waits || isNode(answer, checker.typeToString(answer))) {
      return unsupported('a function that answers at once, and a Rust action answers later');
    }
    const params: Shape[] = signature.getParameters().map((parameter) => {
      const type = checker.getTypeOfSymbol(parameter);
      if (type.getSymbol()?.name === 'FormData') return { kind: 'form' } as const;
      const shape = this.#argument(this.#shape(type, name + pascal(parameter.name), depth + 1));
      const absent = type.flags & F.Union && (type as ts.UnionType).getTypes().some((member) => member.flags & F.Undefined);
      return absent && shape.kind !== 'nullable' && shape.kind !== 'json' ? { kind: 'nullable' as const, inner: shape } : shape;
    });
    if (signature.hasRestParameter) {
      // `...ids: number[]` sends the numbers one by one, or none.
      const rest = params.pop();
      const item = rest?.kind === 'array' ? rest.item : ({ kind: 'json' } as const);
      while (params.length < MOST_ARGUMENTS) params.push(item.kind === 'json' ? item : { kind: 'nullable', inner: item });
    }
    const result = nothing(awaited) || awaited.flags & F.Union && (awaited as ts.UnionType).getTypes().some(nothing) ? undefined : this.#argument(this.#shape(awaited, `${name}Result`, depth + 1));
    return { kind: 'function', params, ...(result && { result }) };
  }

  /** What cannot be compared with a type of Rust's is anything. */
  #argument(shape: Shape): Shape {
    if (shape.kind === 'array') return { kind: 'array', item: this.#argument(shape.item) };
    if (shape.kind === 'nullable') {
      const inner = this.#argument(shape.inner);
      return inner.kind === 'json' ? inner : { kind: 'nullable', inner };
    }
    if (shape.kind === 'object') return { ...shape, fields: shape.fields.map((field) => ({ ...field, type: this.#argument(field.type) })) };
    return ['string', 'strings', 'number', 'boolean'].includes(shape.kind) ? shape : { kind: 'json' };
  }
}

const CONTAINS_ITSELF = 'an object that contains itself; declare it as `unknown` to send any value that can be written as JSON';

/** Something React can show, but not a list or a function of it. */
function isNode(type: ts.Type, text: string): boolean {
  if (/^(React\.)?ReactNode$/.test(text)) return true;
  return !(type.flags & F.Union) && /^(React\.)?(ReactElement|JSX\.Element)(<.*>)?$/.test(text);
}

class Clash extends Error {
  constructor(name: string) {
    super(`the client components use two different types that are both called \`${name}\`. Rename one`);
  }
}
