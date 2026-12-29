// What an editor asks about an `.rsx` file. lsp.ts speaks with the editor.

import { existsSync, readdirSync, readFileSync, realpathSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';

type Shape = { kind: string; values?: string[]; item?: Shape; inner?: Shape; name?: string; value?: Shape; fields?: Prop[] };
type Prop = { name: string; optional: boolean; type: Shape };
/** Where it is, with lines and columns that count from 0. */
export type Place = { file: string; line: number; column: number };
export type Component = Place & { name: string; kind: 'client' | 'server'; props: { name: string; optional: boolean; type: string }[] };
/** `end`: the column after the last letter. */
export type Problem = { file: string; line: number; column: number; end: number; severity: 'error' | 'warning'; message: string };

const FILES = /\.(rsx|rs)$/;

export function filesIn(folder: string, name: RegExp): string[] {
  if (!existsSync(folder)) return [];
  return readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && name.test(entry.name))
    .map((entry) => join(entry.parentPath, entry.name));
}

function describe(type: Shape): string {
  switch (type.kind) {
    case 'json': return 'any';
    case 'node': return 'ReactNode';
    case 'form': return 'FormData';
    case 'function': return 'a Rust action';
    case 'strings': return type.values!.map((value) => `'${value}'`).join(' | ');
    case 'array': return `${/ /.test(describe(type.item!)) ? `(${describe(type.item!)})` : describe(type.item!)}[]`;
    case 'nullable': return `${describe(type.inner!)} | null`;
    case 'promise': return `Promise<${describe(type.value!)}>`;
    case 'object': return `{ ${type.fields!.map((field) => `${field.name}${field.optional ? '?' : ''}: ${describe(field.type)}`).join('; ')} }`;
    default: return type.kind;
  }
}

function parsed<T>(json: string): T | undefined {
  try {
    return JSON.parse(json) as T;
  } catch {
    return undefined;
  }
}

function placeOf(text: string, at: number): { line: number; column: number } {
  const before = text.slice(0, at).split('\n');
  return { line: before.length - 1, column: before.at(-1)!.length };
}

/** The components that the markup of the app in `root` can use. */
export function components(root: string): Component[] {
  const found: Component[] = [];
  const js = join(root, 'resources/js');
  const written = join(js, 'client-props.json');
  // It is absent before the first build, and may be half written now.
  const description = parsed<{ inputs: Record<string, string>; components: Record<string, { props?: Prop[] }> }>(existsSync(written) ? readFileSync(written, 'utf8') : '');
  if (description?.components) {
    for (const [name, { props = [] }] of Object.entries(description.components)) {
      const input = Object.keys(description.inputs).find((path) => new RegExp(`(^|/)${name}(/index)?\\.[jt]sx$`).test(path));
      const file = join(js, input ?? 'client-props.json');
      const text = existsSync(file) ? readFileSync(file, 'utf8') : '';
      const at = Math.max(0, text.search(/export\s+default/));
      found.push({ name, kind: 'client', file, ...placeOf(text, at), props: props.map((prop) => ({ ...prop, type: describe(prop.type) })) });
    }
  }
  for (const file of [...filesIn(join(root, 'resources/rsx'), FILES), ...filesIn(join(root, 'src'), FILES)]) {
    const text = readFileSync(file, 'utf8');
    for (const match of text.matchAll(/\bfn\s+([A-Z]\w*)\s*(?:<[^>(]*>)?\s*\(/g)) {
      const name = match[1]!;
      found.push({ name, kind: 'server', file, ...placeOf(text, match.index + match[0].indexOf(name)), props: fieldsOf(text, `${name}Props`) });
    }
  }
  return found;
}

/** The fields of a Rust struct in this file. */
function fieldsOf(text: string, struct: string): Component['props'] {
  const start = new RegExp(`\\bstruct\\s+${struct}\\b[^{;(]*\\{`).exec(text);
  if (!start) return [];
  const from = start.index + start[0].length;
  const body = text.slice(from, closing(text, from - 1)).replace(/\/\/.*$/gm, '').replace(/#\[[^\]]*\]/g, '');
  const props: Component['props'] = [];
  // A comma in `HashMap<K, V>` or `(A, B)` ends no field.
  let depth = 0;
  let field = '';
  for (const letter of `${body},`) {
    if ('<([{'.includes(letter)) depth++;
    else if ('>)]}'.includes(letter)) depth--;
    if (letter !== ',' || depth > 0) {
      field += letter;
      continue;
    }
    const [, name, type] = /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:r#)?(\w+)\s*:\s*([\s\S]+?)\s*$/.exec(field) ?? [];
    if (name) props.push({ name, optional: false, type: type!.replace(/\s+/g, ' ') });
    field = '';
  }
  return props;
}

/** Where the bracket at `open` is closed. Brackets in texts, letters and comments do not count. */
function closing(text: string, open: number): number {
  let depth = 0;
  for (let at = open; at < text.length; at++) {
    const letter = text[at]!;
    if (letter === '{') depth++;
    else if (letter === '}' && --depth === 0) return at;
    else if (`"'/r`.includes(letter)) at = endOfToken(text, at);
  }
  return text.length;
}

/** The last letter of the text, letter or comment that starts here, or `at` when none does. */
function endOfToken(text: string, at: number): number {
  const rest = text.slice(at, at + 20);
  if (rest[0] === '"') return endOfText(text, at);
  // `'a` without a quote behind it is a lifetime.
  if (rest[0] === "'") return at + (/^'(\\(u\{\w+\}|x..|.)|[^\\'])'/u.exec(rest)?.[0].length ?? 1) - 1;
  const until = (end: string, from: number) => {
    const found = text.indexOf(end, from);
    return found < 0 ? text.length : found + end.length - 1;
  };
  if (rest.startsWith('/*')) return until('*/', at + 2);
  // Not the address in `<a>https://…</a>`.
  if (rest.startsWith('//') && text[at - 1] !== ':') return until('\n', at);
  const raw = /^r(#*)"/.exec(rest);
  return raw && !/\w/.test(text[at - 1] ?? '') ? until(`"${raw[1]}`, at + raw[0].length) : at;
}

function endOfText(text: string, start: number): number {
  let at = start + 1;
  while (at < text.length && text[at] !== '"') at += text[at] === '\\' ? 2 : 1;
  return at;
}

type Tag = {
  name: string;
  /** What the cursor is on, or behind while typing. */
  on: 'name' | 'attribute' | 'space' | 'value';
  /** The attribute that the cursor is on. */
  attribute?: string;
  /** Those that are there already. */
  attributes: string[];
};

/** The tag of a component around `offset`. */
export function tagAt(text: string, offset: number): Tag | undefined {
  let found: Tag | undefined;
  for (const match of text.matchAll(/<\/?([A-Z][\w.]*|(?=[^\w/<=!?-]|$))/g)) {
    if (match.index >= offset) break;
    const name = match[1]!;
    const nameEnd = match.index + match[0].length;
    if (offset <= nameEnd) return { name, on: 'name', attributes: [] };
    if (name === '' || match[0][1] === '/') continue;
    const tag: Tag = { name, on: 'space', attributes: [] };
    let at = nameEnd;
    let inside = false;
    // At a `<` the next tag starts, and this one is still being typed.
    while (at < text.length && text[at] !== '>' && text[at] !== '<') {
      const word = /^[\w-]+/.exec(text.slice(at, at + 100))?.[0];
      let end = at + 1;
      if (word) end = at + word.length;
      else if (text[at] === '{') end = closing(text, at) + 1;
      else if (text[at] === '"') end = endOfText(text, at) + 1;
      if (word) tag.attributes.push(word);
      // Behind the last letter of a word is still on it, and in front of the first too.
      if (word ? offset >= at && offset <= end : offset > at && offset < end) {
        inside = true;
        tag.on = word ? 'attribute' : /[{"]/.test(text[at]!) ? 'value' : 'space';
        if (word) tag.attribute = word;
      } else if (!inside && offset === end) {
        inside = true;
      }
      at = end;
    }
    if (inside || offset === nameEnd) found = tag;
  }
  return found;
}

/** Of the same name, the one in the same file goes first. */
export function find(all: Component[], name: string, file: string): Component | undefined {
  const short = name.split('.').at(-1);
  const named = all.filter((component) => component.name === short);
  return named.find((component) => component.file === file) ?? named[0];
}

export function signature({ name, kind, props }: Component): string {
  const lines = props.map((prop) => `  ${prop.name}${prop.optional ? '?' : ''}: ${prop.type}`);
  return `<${name}${lines.length > 0 ? `\n${lines.join('\n')}\n` : ' '}/>  // ${kind} component`;
}

const COMPILED = /[\\/]out[\\/]rsx[\\/](.+)\.rs$/;

type Span = { file_name: string; line_start: number; column_start: number; column_end: number; is_primary: boolean; label?: string | null; text: { text: string }[] };
type Message = { level: string; message: string; spans: Span[]; children: { level: string; message: string; spans: Span[] }[] };

/** The errors and warnings of `cargo build --message-format=json` that are in the markup. */
export function problems(root: string, stdout: string, stderr: string): Problem[] {
  const found: Problem[] = [];
  /** An error in a constant of the library. The notes after it name the markup. */
  let elsewhere: Message | undefined;
  for (const line of stdout.split('\n')) {
    if (!line.startsWith('{')) continue;
    const { reason, message, manifest_path: of } = parsed<{ reason: string; message: Message; manifest_path?: string }>(line) ?? {};
    // Another crate can have a file of the same name.
    if (reason !== 'compiler-message' || !message || (of !== undefined && !same(dirname(of), root))) continue;
    const spans = [...message.spans.filter((span) => span.is_primary), ...message.spans, ...message.children.flatMap((child) => child.spans)];
    const span = spans.find(({ file_name }) => COMPILED.test(file_name));
    if (message.level === 'error' && !span) elsewhere = message;
    const about = message.level === 'note' ? elsewhere : message;
    if (!span || !about || !['error', 'warning'].includes(about.level)) continue;
    if (about === elsewhere) elsewhere = undefined;
    const problem = inMarkup(root, span, about);
    if (problem && !found.some((other) => JSON.stringify(other) === JSON.stringify(problem))) found.push(problem);
  }
  // A mistake in the markup itself: the build script says where.
  for (const [, path, line, column, message] of stderr.matchAll(/^\s*(\S+\.(?:rsx|mdx)):(\d+):(\d+): (.+)$/gm)) {
    const file = join(root, relative(root, join(root, path!)));
    const text = lineOf(file, Number(line) - 1);
    const start = units(text, Number(column) - 1);
    const word = /^(<?\/?[\w.-]+|.)/.exec(text.slice(start))?.[0] ?? ' ';
    found.push({ file, line: Number(line) - 1, column: start, end: start + word.length, severity: 'error', message: message! });
  }
  return found;
}

/** Rust counts letters, and JavaScript and editors count an emoji as two. */
const units = (line: string, letters: number) => [...line].slice(0, letters).join('').length;

function same(a: string, b: string): boolean {
  try {
    return realpathSync(a) === realpathSync(b);
  } catch {
    return false;
  }
}

/** Why a build failed that says nothing of a place in the app: the end of what it wrote. */
export function unexplained(stdout: string, stderr: string): string | undefined {
  if (stdout.includes('"reason":"compiler-message"') && stdout.includes('"level":"error"')) return undefined;
  const lines = stderr.split('\n').map((line) => line.trim()).filter(Boolean);
  const own = lines.lastIndexOf('--- stderr');
  const first = own >= 0 ? own + 1 : lines.findIndex((line) => line.startsWith('error'));
  return lines.slice(Math.max(0, first), Math.max(0, first) + 3).join('\n') || 'the build failed';
}

const lineOf = (file: string, line: number) => (existsSync(file) ? (readFileSync(file, 'utf8').split('\n')[line] ?? '') : '');

function inMarkup(root: string, span: Span, { level, message, children }: Message): Problem | undefined {
  const module = COMPILED.exec(span.file_name)![1]!.replaceAll('\\', '/');
  const file = ['rsx', 'mdx'].map((kind) => join(root, `resources/rsx/${module}.${kind}`)).find(existsSync);
  if (!file) return undefined;
  // The compiled file has the same lines. Columns differ, so the text itself is looked up.
  const line = span.line_start - 1;
  const source = lineOf(file, line);
  const compiled = span.text[0]?.text ?? '';
  const [start, end] = [units(compiled, span.column_start - 1), units(compiled, span.column_end - 1)];
  const [text] = [compiled.slice(start, end), argumentAfter(compiled, end)].filter((text) => text.length > 1 && source.split(text).length === 2);
  const column = text ? source.indexOf(text) : source.length - source.trimStart().length;
  const help = children.filter((child) => child.level === 'help' && child.spans.length === 0 && !/trait|expected `/.test(child.message));
  return {
    file,
    line,
    column,
    end: text ? column + text.length : Math.max(column + 1, source.trimEnd().length),
    severity: level as Problem['severity'],
    message: readable([span.is_primary && span.label && !message.includes(span.label) ? `${message}: ${span.label}` : message, ...help.map((child) => `help: ${child.message}`)].join('\n')),
  };
}

/** In `required::<ts::string, _>(value)`, where the compiler marks `_`: the text `value`. */
function argumentAfter(line: string, at: number): string {
  const start = /^[^(]*?>\(/.exec(line.slice(at));
  if (!start) return '';
  const from = at + start[0].length;
  let depth = 0;
  for (let end = from; end < line.length; end++) {
    const letter = line[end]!;
    if (letter === '"') end = endOfText(line, end);
    else if ('([{'.includes(letter)) depth++;
    else if (')]}'.includes(letter) && depth-- === 0) return line.slice(from, end).trim();
    else if (letter === ',' && depth === 0) return line.slice(from, end).trim();
  }
  return '';
}

const readable = (message: string) =>
  message
    .replace(/^evaluation panicked: /, '')
    .replace(/(?:::)?inertia_rsc::props::ts::/g, '')
    .replace(/std::string::String/g, 'String')
    .replace(/std::option::Option/g, 'Option');
