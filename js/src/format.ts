// Formats `.rsx` files. rustfmt does the Rust, in which each element is a name. The markup keeps the lines that
// it has: they get their indentation, and a line that is too long is broken where that changes nothing. What
// comes out is read again and compared, so a file is never changed in what it means.

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { isTag, skipToken } from './rust-view.js';

type Rust = { source: string; parts: (string | Element)[]; /** Only comments and spaces. */ empty: boolean };
type Attribute = { name: string; text?: string; rust?: Rust; comment?: string };
type Item = string | Element | Rust;
type Element = {
  name: string;
  attributes: Attribute[];
  /** `<br />` */
  closed: boolean;
  /** Its content starts on a line of its own. */
  opened: boolean;
  /** By line. An empty one is an empty line. */
  lines: Item[][];
  source: string;
};

const NAME = /^[\p{L}\p{N}_.:-]+/u;
const WORD = /^[\p{L}\p{N}_]+/u;
const isRust = (item: Item): item is Rust => typeof item === 'object' && 'parts' in item;

export class FormatError extends Error {}

/** The Rust of a file, with its elements. Throws where the compiler does too. */
export function parse(text: string): Rust {
  let at = 0;
  const wrong = (message: string, where = at): never => {
    const before = text.slice(0, where).split('\n');
    throw new FormatError(`${before.length}:${[...before.at(-1)!].length + 1}: ${message}`);
  };

  function rust(open?: number): Rust {
    const from = at;
    const parts: (string | Element)[] = [];
    let start = at;
    let depth = 0;
    let mayStart = true;
    let empty = true;
    for (;;) {
      if (at >= text.length) {
        if (open !== undefined) wrong('this `{` is never closed', open);
        break;
      }
      const letter = text[at]!;
      const end = /\s/.test(letter) ? at + 1 : skipToken(text, at);
      if (end > at) {
        if (!/[\s/]/.test(letter)) mayStart = empty = false;
        at = end;
        continue;
      }
      if (letter === '}' && depth === 0 && open !== undefined) break;
      empty = false;
      if (letter === '<' && mayStart && isTag(text, at)) {
        parts.push(text.slice(start, at), element());
        start = at;
        mayStart = false;
        continue;
      }
      const word = WORD.exec(text.slice(at, at + 200))?.[0];
      if (word) {
        at += word.length;
        mayStart = word === 'return' || word === 'break';
        continue;
      }
      if (letter === '{') depth++;
      else if (letter === '}') depth = Math.max(0, depth - 1);
      mayStart = '([{},;=|&'.includes(letter) || (letter === '>' && text[at - 1] === '=');
      at++;
    }
    parts.push(text.slice(start, at));
    return { source: text.slice(from, at), parts, empty };
  }

  /** `{…}`, without its braces. */
  function braces(): Rust {
    const open = at++;
    const found = rust(open);
    at++;
    return found;
  }

  function element(): Element {
    const from = at;
    const name = NAME.exec(text.slice(at + 1, at + 200))?.[0] ?? '';
    at += 1 + name.length;
    const found: Element = { name, attributes: [], closed: false, opened: false, lines: [], source: '' };
    for (;;) {
      while (/\s/.test(text[at] ?? '')) at++;
      if (at >= text.length) wrong(`<${name}> is never closed`, from);
      if (text.startsWith('/>', at)) {
        at += 2;
        found.closed = true;
        found.source = text.slice(from, at);
        return found;
      }
      if (text[at] === '>') break;
      if (text[at] === '/') {
        const end = skipToken(text, at);
        if (end === at) wrong(`unexpected \`/\` in <${name}>`);
        found.attributes.push({ name: '', comment: text.slice(at, end).trimEnd() });
        at = end;
      } else if (text[at] === '{') {
        const spread = /^\{\s*\.\.\./.exec(text.slice(at, at + 200))?.[0] ?? wrong('expected `name={value}` or `{...values}`');
        const open = at;
        at += spread.length;
        found.attributes.push({ name: '...', rust: rust(open) });
        at++;
      } else {
        const attribute: Attribute = { name: NAME.exec(text.slice(at, at + 200))?.[0] ?? wrong(`unexpected \`${text[at]}\` in <${name}>`) };
        at += attribute.name.length;
        const equals = /^\s*=\s*/.exec(text.slice(at, at + 200))?.[0];
        if (equals) {
          at += equals.length;
          const quote = text[at]!;
          if (quote === '{') attribute.rust = braces();
          else {
            const end = `"'`.includes(quote) ? text.indexOf(quote, at + 1) : -1;
            if (end < 0) wrong(`\`${attribute.name}\` needs a "string" or a {value}`);
            attribute.text = text.slice(at, end + 1);
            at = end + 1;
          }
        }
        found.attributes.push(attribute);
      }
    }
    at++;

    let line: Item[] = [];
    let first = true;
    const next = () => {
      if (first && line.length === 0) found.opened = true;
      else if (line.length > 0 || found.lines.at(-1)?.length !== 0) found.lines.push(line);
      first = false;
      line = [];
    };
    for (;;) {
      if (at >= text.length) wrong(`<${name}> is never closed`, from);
      const closing = /^<\/\s*([\p{L}\p{N}_.:-]*)\s*>/u.exec(text.slice(at, at + 200));
      if (closing) {
        if (closing[1] !== name) wrong(`expected </${name}>`);
        at += closing[0].length;
        if (line.length > 0) found.lines.push(line);
        while (found.lines.at(-1)?.length === 0) found.lines.pop();
        while (found.lines[0]?.length === 0) found.lines.shift();
        found.source = text.slice(from, at);
        return found;
      }
      if (text[at] === '{') line.push(braces());
      else if (text[at] === '<') line.push(isTag(text, at) ? element() : wrong('write `&lt;` for a literal `<`'));
      else {
        const end = at + /^[^<{]+/.exec(text.slice(at))![0].length;
        const pieces = text.slice(at, end).split('\n');
        if (pieces.some((piece) => piece.includes('}'))) wrong('write `&#125;` for a literal `}`');
        pieces.forEach((piece, number) => {
          if (number > 0) next();
          // Spaces at a line break mean nothing. Others do.
          let kept = number > 0 ? piece.replace(/^[ \t\r]+/, '') : piece;
          if (number < pieces.length - 1) kept = kept.replace(/[ \t\r]+$/, '');
          if (kept) line.push(kept);
        });
        at = end;
      }
    }
  }

  return rust();
}

/** What may not change: the elements with all that is in them, and the words of the Rust, which may get another order. */
function meaning(rust: Rust): unknown {
  const words: string[] = [];
  const elements: unknown[] = [];
  for (const part of rust.parts) {
    if (typeof part !== 'string') {
      const content: unknown[] = [];
      for (const line of part.lines) {
        if (line.length === 0) continue;
        if (typeof line[0] === 'string' && typeof content.at(-1) === 'string') content.push(`${content.pop() as string} ${line[0]}`, ...line.slice(1).map(meaningOf));
        else content.push(...line.map(meaningOf));
      }
      elements.push([part.name, part.attributes.map(({ name, text, rust, comment }) => [name, text, rust && meaning(rust), comment]), content]);
      continue;
    }
    for (let at = 0; at < part.length; ) {
      const end = skipToken(part, at);
      const word = end > at ? part.slice(at, end) : WORD.exec(part.slice(at))?.[0];
      // Comments get another indentation, or another line.
      if (word) words.push(/^\/[/*]/.test(word) ? word.replace(/\s+/g, '') : word);
      at += word?.length || 1;
    }
  }
  return [words.sort(), elements];
}
const meaningOf = (item: Item) => (typeof item === 'string' ? item : isRust(item) ? meaning(item) : meaning({ source: '', parts: [item], empty: false }));

/** Settings that rustfmt finds too, from the folder of the file up. */
export type Options = { cwd: string; width?: number; edition?: string };

export function optionsFor(folder: string): Options {
  const options: Options = { cwd: folder };
  for (let here = folder; ; here = dirname(here)) {
    for (const name of ['rustfmt.toml', '.rustfmt.toml']) {
      const file = join(here, name);
      if (options.width === undefined && existsSync(file)) options.width = Number(/^\s*max_width\s*=\s*(\d+)/m.exec(readFileSync(file, 'utf8'))?.[1] ?? 100);
    }
    const app = join(here, 'Cargo.toml');
    if (options.edition === undefined && existsSync(app)) options.edition = /^\s*edition\s*=\s*"(\d+)"/m.exec(readFileSync(app, 'utf8'))?.[1];
    if (here === dirname(here)) return options;
  }
}

/** What rustfmt writes in another way, with the same meaning. */
const REWRITES = ['merge_derives', 'use_field_init_shorthand', 'use_try_shorthand', 'force_explicit_abi'];

function rustfmt(source: string, { cwd, edition }: Options, rewrites: boolean): string {
  const config = ['newline_style=Unix', ...(rewrites ? [] : REWRITES.map((name) => `${name}=false`))].join();
  const { status, stdout, stderr, error } = spawnSync('rustfmt', ['--edition', edition ?? '2024', '--emit', 'stdout', '--config', config], { input: source, cwd, encoding: 'utf8', maxBuffer: 1 << 28 });
  if (error) throw new FormatError(`rustfmt did not start: ${error.message}. \`rustup component add rustfmt\` installs it`);
  if (status !== 0) throw new FormatError(/^error[^:]*: (.+)$/m.exec(stderr)?.[1] ?? 'rustfmt cannot read the Rust in it');
  return stdout;
}

/** The text of a file, formatted. */
export function format(text: string, options: Options): string {
  // The line ends stay as they are in the file.
  const windows = /^[^\n]*\r\n/.test(text);
  let now = text.replaceAll('\r\n', '\n');
  // A line that is broken can let another one fit.
  for (let tries = 0; tries < 4; tries++) {
    const next = once(now, options, true) ?? once(now, options, false);
    if (next === undefined) throw new FormatError('formatting would change more than spaces and line breaks, so this file was left as it is');
    if (next === now) break;
    now = next;
  }
  return windows ? now.replaceAll('\n', '\r\n') : now;
}

/** Nothing when the result would not be the same words. Then `rewrites` can be the reason. */
function once(text: string, options: Options, rewrites: boolean): string | undefined {
  const width = options.width ?? 100;
  const file = parse(text);
  /** Each piece of Rust by how deep it is in the markup. */
  const levels: Rust[][] = [];
  const collect = (rust: Rust, depth: number) => {
    (levels[depth] ??= []).push(rust);
    for (const part of rust.parts) if (typeof part !== 'string') inside(part, depth + 1);
  };
  const inside = (element: Element, depth: number) => {
    for (const { rust } of element.attributes) if (rust) collect(rust, depth);
    for (const item of element.lines.flat()) if (isRust(item)) collect(item, depth);
      else if (typeof item !== 'string') inside(item, depth + 1);
  };
  collect(file, 0);
  // A level can have no Rust.
  for (let depth = 0; depth < levels.length; depth++) levels[depth] ??= [];

  const done = new Map<Rust, string>();
  /** Stays as it is. */
  const asItIs = new Set<Rust>();
  let count = 0;
  let mark = '__rsx';
  while (text.includes(mark)) mark += 'x';
  const names = new Map<string, Element>();
  /** The Rust with names for its elements. */
  const named = (rust: Rust) =>
    rust.parts
      .map((part, index) => {
        if (typeof part === 'string') return part;
        const name = `${mark}${count++}_`;
        const before = rust.parts[index - 1] as string;
        // On a line of its own in a block. Behind `|film| ` a long name would get braces around it.
        const long = /[{;]\s*$/.test(before) && (part.opened || flat(part).length > 40);
        const padded = long ? name.padEnd(70, '_') : name;
        names.set(padded, part);
        return padded;
      })
      .join('');

  // From the inside out: how long an element is depends on the Rust in it.
  for (let depth = levels.length - 1; depth > 0; depth--) {
    const pieces: Rust[] = [];
    for (const rust of levels[depth]!) {
      // A comment at the end would hide the `}`, and lines of a text cannot move.
      const texts = rust.parts.filter((part) => typeof part === 'string').join('');
      if (rust.empty || hasLongText(texts) || endsInComment(rust.source)) asItIs.add(rust);
      else pieces.push(rust);
    }
    if (pieces.length === 0) continue;
    const marks = pieces.map((rust, index) => `fn __piece${index}() {\n${'if __deep {\n'.repeat(depth)}${named(rust)}\n${'}\n'.repeat(depth)}}\n`);
    const lines = rustfmt(marks.join('\n'), options, rewrites).split('\n');
    for (const [index, rust] of pieces.entries()) {
      const start = lines.indexOf(`fn __piece${index}() {`) + 1 + depth;
      const end = lines.indexOf('}', start) - depth;
      const indent = /^\s*/.exec(lines[start]!)![0].length;
      const found = lines.slice(start, end).map((line) => line.slice(Math.min(indent, /^\s*/.exec(line)![0].length))).join('\n');
      // rustfmt keeps a short one on one line where it is a value, and to rustfmt this is none.
      const choice = /^if ([^{}\n]+) \{\n *([^{}\n;]+)\n\} else \{\n *([^{}\n;]+)\n\}$/.exec(found);
      const short = choice && `if ${choice[1]} { ${choice[2]} } else { ${choice[3]} }`;
      done.set(rust, short && short.length <= 50 && !short.includes(mark) && !short.includes('//') ? short : found);
    }
  }
  const whole = fill(rustfmt(named(file), options, rewrites));

  const before = JSON.stringify(meaning(file));
  let after: string | undefined;
  try {
    after = JSON.stringify(meaning(parse(whole)));
  } catch {
    // Said below.
  }
  return before === after ? whole : undefined;

  /** Rust with its elements in the place of their names. */
  function fill(rust: string, indent = '', column = 0): string {
    return rust
      .split('\n')
      .map((line, number) => {
        const own = (number > 0 && line ? indent : '') + /^\s*/.exec(line)![0];
        let out = number > 0 && line ? indent : '';
        const pieces = line.split(new RegExp(`(${mark}\\d+_+)`));
        pieces.forEach((piece, index) => {
          const element = index % 2 === 1 ? names.get(piece) : undefined;
          if (!element) return void (out += piece);
          const last = out.split('\n').at(-1)!.length + (number === 0 && !out.includes('\n') ? column : 0);
          // The lines of the first one start where the line of the tag around it does.
          out += print(element, number === 0 ? indent + /^\s*/.exec(line)![0] : own, last, pieces[index + 1]!.length);
        });
        return out;
      })
      .join('\n');
  }

  function attribute({ name, text, rust, comment }: Attribute, indent: string, column: number): string {
    if (comment !== undefined) return comment;
    if (rust === undefined) return text === undefined ? name : `${name}=${text}`;
    return name === '...' ? `{...${value(rust, indent, column + 4)}}` : `${name}={${value(rust, indent, column + name.length + 2)}}`;
  }

  /** What is between the braces. */
  function value(rust: Rust, indent: string, column: number): string {
    if (asItIs.has(rust)) {
      const source = rust.source.trim();
      return endsInComment(source) ? `${source}\n${indent}` : source;
    }
    const formatted = done.get(rust)!;
    // More than one statement does not start behind the brace.
    if (formatted.split('\n').slice(1).some((line) => /^[^\s)}\]]/.test(line))) return `\n${indent}    ${fill(formatted, `${indent}    `)}\n${indent}`;
    return fill(formatted, indent, column);
  }

  function item(one: Item, indent: string, column: number, rest: number): string {
    if (typeof one === 'string') return one;
    return isRust(one) ? `{${value(one, indent, column + 1)}}` : print(one, indent, column, rest);
  }

  function tag({ name, attributes, closed }: Element, indent: string, column: number): string {
    let out = `<${name}`;
    for (const one of attributes) out += ` ${attribute(one, indent, column + out.length + 1)}`;
    return `${out}${closed ? ' />' : '>'}`;
  }

  /** On one line, or with a line break when that is not possible. */
  function flat(element: Element): string {
    if (element.opened || element.lines.length > 1 || element.attributes.some(({ comment }) => comment)) return '\n';
    const start = tag(element, '', 0);
    return element.closed ? start : `${start}${(element.lines[0] ?? []).map((one) => item(one, '', 0, 0)).join('')}</${element.name}>`;
  }

  /** `rest`: how much follows on its last line. */
  function print(element: Element, indent: string, column: number, rest: number): string {
    const short = flat(element);
    if (!short.includes('\n') && column + short.length + rest <= width) return short;
    const { name, attributes, lines, closed } = element;
    const deeper = `${indent}    `;

    let start = attributes.some(({ comment }) => comment) ? '\n' : tag(element, indent, column);
    const longest = start.split('\n')[0]!.length + column;
    if ((start.startsWith('\n') || longest > width) && attributes.length > 0) {
      start = `<${name}\n${attributes.map((one) => `${deeper}${attribute(one, deeper, deeper.length)}`).join('\n')}\n${indent}${closed ? '/>' : '>'}`;
    }
    if (closed) return start;
    const end = `</${name}>`;
    if (lines.length === 0) return `${start}${end}`;

    // A space at the edge means something there, and nothing next to a line break.
    const [first, last] = [lines[0]![0]!, lines.at(-1)!.at(-1)!];
    const edges = (typeof first === 'string' && /^[ \t]/.test(first)) || (typeof last === 'string' && /[ \t]$/.test(last));
    const single = lines.length === 1 && !element.opened;
    const line = (items: Item[], indent: string, column: number, rest: number) => {
      let out = '';
      items.forEach((one, index) => {
        const before = out.split('\n');
        const here = before.at(-1)!.length + (before.length === 1 ? column : 0);
        out += item(one, indent, here, index === items.length - 1 ? rest : 0);
      });
      return out;
    };
    if (single) {
      const row = `${start}${line(lines[0]!, indent, start.split('\n').at(-1)!.length + (start.includes('\n') ? 0 : column), end.length + rest)}${end}`;
      const fits = row.split('\n').every((one, index) => one.length + (index === 0 ? column : 0) <= width);
      if (edges || (fits && row.includes('\n'))) return row;
    }
    if (edges) return element.source; // Its lines cannot move.
    return [start, ...lines.map((items) => (items.length === 0 ? '' : `${deeper}${line(items, deeper, deeper.length, 0)}`)), `${indent}${end}`].join('\n');
  }
}

/** A brace behind it would be part of the comment. */
function endsInComment(rust: string): boolean {
  let comment = false;
  for (let at = 0; at < rust.length; at++) {
    const end = skipToken(rust, at);
    if (end > at || !/\s/.test(rust[at]!)) comment = rust.startsWith('//', at) && end > at;
    at = Math.max(at, end - 1);
  }
  return comment;
}

/** Is there a text or a comment of more than one line in it? */
function hasLongText(rust: string): boolean {
  for (let at = 0; at < rust.length; at++) {
    const end = skipToken(rust, at);
    if (end > at && rust.slice(at, end).includes('\n')) return true;
    at = Math.max(at, end - 1);
  }
  return false;
}
