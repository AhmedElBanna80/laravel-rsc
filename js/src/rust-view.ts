// The Rust of an `.rsx` file for rust-analyzer: the same text, in which markup has become blocks and spaces.
// `<li key={film.id}>{film.title}</li>` is `{       {film.id} {film.title}    }`. Everything that stays is at
// its own place, so positions are the same in both. Unlike the compiler it takes what is still being typed.

const WORD = /[\p{L}\p{N}_]/u;

/** Is `<` at `at`, where an expression may start, a tag? The same rule as in the compiler, parse.rs. */
export function isTag(text: string, at: number): boolean {
  if (text[at + 1] === '>') return true;
  const name = /^<[\p{L}_][\p{L}\p{N}_.:-]*/u.exec(text.slice(at, at + 200))?.[0];
  if (!name) return false;
  const rest = text.slice(at + name.length, at + name.length + 200);
  return !/^(<|>::|\s*as\s)/.test(rest);
}

/** The text behind the comment, text, letter or lifetime that starts at `at`, or `at` when none does. */
export function skipToken(text: string, at: number): number {
  const until = (end: string, from: number) => {
    const found = text.indexOf(end, from);
    return found < 0 ? text.length : found + end.length;
  };
  switch (text[at]) {
    case '/': {
      if (text[at + 1] === '/') return Math.max(at, until('\n', at) - (text.includes('\n', at) ? 1 : 0));
      if (text[at + 1] !== '*') return at;
      let depth = 0;
      for (let here = at; here < text.length; here++) {
        if (text.startsWith('/*', here)) depth++, here++;
        else if (text.startsWith('*/', here) && (here++, --depth === 0)) return here + 1;
      }
      return text.length;
    }
    case '"': {
      let here = at + 1;
      while (here < text.length && text[here] !== '"') here += text[here] === '\\' ? 2 : 1;
      return Math.min(here + 1, text.length);
    }
    case "'":
      return at + (/^'(\\(u\{\w+\}|x..|.)|[^\\'])'/su.exec(text.slice(at, at + 16))?.[0].length ?? 1);
    default: {
      const raw = /^[bc]?r(#*)"/.exec(text.slice(at, at + 40));
      return raw ? until(`"${raw[1]}`, at + raw[0].length) : at;
    }
  }
}

export function rustView(text: string): { text: string; /** Is this place Rust, and not markup? */ isRust: (offset: number) => boolean } {
  const out: string[] = [];
  /** Rust from here to there. */
  const ranges: [number, number][] = [];
  let at = 0;

  const blank = (to: number) => {
    out.push(text.slice(at, to).replace(/[^\r\n]/g, ' '));
    at = to;
  };
  /** One letter of the text becomes this one. */
  const put = (letter: string) => {
    out.push(letter);
    at++;
  };

  /** Up to the `}` of the block that is open, or to the end. */
  function rust(nested: boolean): void {
    let start = at;
    let depth = 0;
    let mayStart = true;
    const keep = () => {
      out.push(text.slice(start, at));
      ranges.push([start, at]);
    };
    while (at < text.length) {
      const letter = text[at]!;
      if (/\s/.test(letter)) {
        at++;
        continue;
      }
      const end = skipToken(text, at);
      if (end > at) {
        if (letter !== '/') mayStart = false;
        at = end;
        continue;
      }
      if (letter === '}' && depth === 0 && nested) break;
      if (letter === '<' && mayStart && isTag(text, at)) {
        keep();
        element([]);
        start = at;
        mayStart = false;
        continue;
      }
      if (WORD.test(letter)) {
        const word = /^[\p{L}\p{N}_]+/u.exec(text.slice(at))![0];
        at += word.length;
        mayStart = word === 'return' || word === 'break';
        continue;
      }
      if (letter === '{') depth++;
      else if (letter === '}') depth = Math.max(0, depth - 1);
      mayStart = '([{},;=|&'.includes(letter) || (letter === '>' && text[at - 1] === '=');
      at++;
    }
    keep();
  }

  /** A block of Rust in markup, with its braces. */
  function braces(): void {
    put('{');
    const spread = /^\s*\.\.\./.exec(text.slice(at, at + 100))?.[0];
    if (spread) blank(at + spread.length);
    rust(true);
    if (at < text.length) put('}');
  }

  /** From `<` to behind the closing tag. `outer`: the tags around it. */
  function element(outer: string[]): void {
    const name = /^<([\p{L}\p{N}_.:-]*)/u.exec(text.slice(at, at + 200))![1]!;
    put('{');
    blank(at + name.length);
    // Attributes. A `<` here is the next tag, and this one is still being typed.
    for (;;) {
      const letter = text[at];
      if (letter === undefined || letter === '<') return void close();
      if (letter === '{') braces();
      else if (letter === '/' && text[at + 1] === '>') {
        blank(at + 1);
        return put('}');
      } else if (letter === '>') {
        blank(at + 1);
        break;
      } else if (letter === '"' || letter === "'") {
        const end = text.indexOf(letter, at + 1);
        blank(end < 0 ? text.length : end + 1);
      } else if (letter === '/' && /[/*]/.test(text[at + 1] ?? '')) blank(skipToken(text, at));
      else blank(at + 1);
    }
    const tags = [...outer, name];
    for (;;) {
      const letter = text[at];
      if (letter === undefined) return void close();
      if (letter === '{') braces();
      else if (letter === '<' && text[at + 1] === '/') {
        const closing = /^<\/\s*([\p{L}\p{N}_.:-]*)\s*>?/u.exec(text.slice(at, at + 200))!;
        // That of a tag around this one: this one has none yet.
        if (closing[1] !== name && outer.includes(closing[1]!)) return void close();
        blank(at + closing[0].length - 1);
        if (closing[1] === name) return put('}');
        blank(at + 1);
      } else if (letter === '<' && isTag(text, at)) element(tags);
      else blank(at + 1);
    }
  }

  /** The block of a tag that is not closed. The last space of its line has room for that. */
  function close(): void {
    for (let piece = out.length - 1; piece >= 0; piece--) {
      if (!out[piece]!.endsWith(' ')) continue;
      out[piece] = `${out[piece]!.slice(0, -1)}}`;
      return;
    }
  }

  rust(false);
  return { text: out.join(''), isRust: (offset) => ranges.some(([from, to]) => offset >= from && offset <= to) };
}
