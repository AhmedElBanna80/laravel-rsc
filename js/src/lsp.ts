// A language server for `.rsx` files: `inertia-rsc lsp`. It speaks the Language Server Protocol
// over its input and output, so any editor that knows the protocol can start it.

import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { existsSync } from 'node:fs';
import { sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { components, find, problems, signature, tagAt, unexplained, type Component } from './editor.js';

type Position = { line: number; character: number };
type Params = {
  textDocument: { uri: string; text: string };
  position: Position;
  contentChanges: { text: string }[];
  changes: { uri: string }[];
  /** `build`: the command that compiles the app, such as `cargo build -p shop`. */
  initializationOptions?: { build?: string } | null;
};
type Request = { id?: number | string; method?: string; params: Params };

/** Files are often saved together. */
const TOGETHER = 200;

export function serve(input: NodeJS.ReadableStream = process.stdin, output: NodeJS.WritableStream = process.stdout): void {
  const texts = new Map<string, string>();
  const checks = new Map<string, Check>();
  let command = ['cargo', 'build'];

  const send = (message: object) => {
    const body = JSON.stringify({ jsonrpc: '2.0', ...message });
    output.write(`Content-Length: ${Buffer.byteLength(body)}\r\n\r\n${body}`);
  };
  const check = (uri: string) => {
    const root = appOf(uri);
    if (root === undefined) return;
    if (!checks.has(root)) checks.set(root, new Check(root, command, send));
    checks.get(root)!.soon();
  };
  /** The component, and what of its tag the cursor is on. */
  const at = ({ textDocument: { uri }, position }: Params) => {
    const root = appOf(uri);
    const text = texts.get(uri);
    if (root === undefined || text === undefined) return undefined;
    const tag = tagAt(text, offsetOf(text, position));
    return tag && { tag, all: components(root), file: fileURLToPath(uri) };
  };

  const answers: Record<string, (params: Params) => unknown> = {
    initialize: ({ initializationOptions }) => {
      const build = initializationOptions?.build?.trim();
      if (build) command = build.split(/\s+/);
      return {
        serverInfo: { name: 'inertia-rsc' },
        capabilities: {
          textDocumentSync: { openClose: true, change: 1, save: true },
          definitionProvider: true,
          hoverProvider: true,
          completionProvider: { triggerCharacters: ['<', ' '] },
        },
      };
    },
    shutdown: () => null,
    'textDocument/definition': (params) => {
      const here = at(params);
      const to = here?.tag.on === 'name' ? find(here.all, here.tag.name, here.file) : undefined;
      if (!to) return null;
      const start = { line: to.line, character: to.column };
      return { uri: pathToFileURL(to.file).href, range: { start, end: start } };
    },
    'textDocument/hover': (params) => {
      const here = at(params);
      const component = here && find(here.all, here.tag.name, here.file);
      if (!component) return null;
      const prop = component.props.find(({ name }) => name === here.tag.attribute);
      if (here.tag.on === 'name') return shown(signature(component));
      return here.tag.on === 'attribute' && prop ? shown(`${prop.name}${prop.optional ? '?' : ''}: ${prop.type}`) : null;
    },
    'textDocument/completion': (params) => {
      const here = at(params);
      if (!here) return [];
      const { tag, all, file } = here;
      if (tag.on === 'name') return names(all).map((component) => ({ label: component.name, kind: 7, detail: `${component.kind} component` }));
      const component = tag.on === 'value' ? undefined : find(all, tag.name, file);
      return (component?.props ?? [])
        .filter(({ name }) => name !== 'children' && (name === tag.attribute || !tag.attributes.includes(name)))
        .map(({ name, optional, type }) => ({
          label: name,
          kind: 10,
          detail: `${name}${optional ? '?' : ''}: ${type}`,
          // What is needed goes first.
          sortText: `${optional ? 1 : 0}${name}`,
          insertText: type === 'boolean' ? name : `${name}={$1}`,
          insertTextFormat: 2,
        }));
    },
  };
  const notices: Record<string, (params: Params) => void> = {
    'textDocument/didOpen': ({ textDocument: { uri, text } }) => {
      const first = ![...texts.keys()].some((other) => appOf(other) === appOf(uri));
      texts.set(uri, text);
      if (first) check(uri);
    },
    'textDocument/didChange': ({ textDocument: { uri }, contentChanges }) => void texts.set(uri, contentChanges.at(-1)!.text),
    'textDocument/didClose': ({ textDocument: { uri } }) => void texts.delete(uri),
    'textDocument/didSave': ({ textDocument: { uri } }) => check(uri),
    'workspace/didChangeWatchedFiles': ({ changes }) => changes.forEach(({ uri }) => check(uri)),
    exit: () => {
      checks.forEach((check) => check.stop());
      process.exit();
    },
  };

  let rest: Buffer = Buffer.alloc(0);
  input.on('data', (data: Buffer) => {
    rest = Buffer.concat([rest, data]);
    for (;;) {
      const head = rest.indexOf('\r\n\r\n');
      const length = head < 0 ? undefined : /content-length: *(\d+)/i.exec(rest.toString('latin1', 0, head))?.[1];
      if (length === undefined || rest.length < head + 4 + Number(length)) return;
      const body = rest.toString('utf8', head + 4, head + 4 + Number(length));
      rest = rest.subarray(head + 4 + Number(length));
      let message: Request;
      try {
        message = JSON.parse(body) as Request;
      } catch {
        send({ id: null, error: { code: -32700, message: 'this is not JSON' } });
        continue;
      }
      hear(message);
    }
  });
  // The editor is gone.
  input.on('end', () => notices.exit!({} as Params));
  for (const signal of ['SIGTERM', 'SIGINT', 'SIGHUP'] as const) process.once(signal, () => notices.exit!({} as Params));

  function hear({ id, method = '', params }: Request): void {
    if (id === undefined) return notices[method]?.(params);
    const answer = answers[method];
    if (!answer) return send({ id, error: { code: -32601, message: `${method} is not known` } });
    try {
      send({ id, result: answer(params) });
    } catch (error) {
      send({ id, error: { code: -32603, message: (error as Error).message } });
    }
  }
}

const shown = (code: string) => ({ contents: { kind: 'markdown', value: `\`\`\`tsx\n${code}\n\`\`\`` } });
const names = (all: Component[]) => [...new Map(all.map((component) => [component.name, component])).values()];

/** The folder with the `Cargo.toml` that a file belongs to. */
function appOf(uri: string): string | undefined {
  let parts: string[];
  try {
    parts = fileURLToPath(uri).split(sep);
  } catch {
    return undefined; // Not a file of this computer.
  }
  if (parts.includes('target') || parts.includes('node_modules')) return undefined;
  while (parts.length > 1) {
    parts.pop();
    const folder = parts.join(sep);
    if (existsSync(`${folder}${sep}Cargo.toml`) && existsSync(`${folder}${sep}resources${sep}rsx`)) return folder;
  }
  return undefined;
}

function offsetOf(text: string, { line, character }: Position): number {
  let start = 0;
  for (let at = 0; at < line; at++) {
    const end = text.indexOf('\n', start);
    if (end < 0) return text.length;
    start = end + 1;
  }
  return Math.min(start + character, text.length);
}

/** Cargo and what it has started: compilers and build scripts would go on without it. */
function stopAll({ pid, exitCode, signalCode }: ChildProcess): void {
  if (pid === undefined || exitCode !== null || signalCode !== null) return;
  if (process.platform === 'win32') return void spawnSync('taskkill', ['/pid', String(pid), '/t', '/f']);
  try {
    process.kill(-pid); // Its process group.
  } catch {
    // It has just ended.
  }
}

/** Builds one app, and tells the editor what is wrong in its markup. */
class Check {
  #timer: ReturnType<typeof setTimeout> | undefined;
  #building: ChildProcess | undefined;
  /** Files that have a mark in the editor now. */
  #marked = new Set<string>();
  #reason: string | undefined;

  constructor(
    readonly root: string,
    readonly command: string[],
    readonly send: (message: object) => void,
  ) {}

  soon(): void {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.#run(), TOGETHER);
  }

  stop(): void {
    clearTimeout(this.#timer);
    if (this.#building) stopAll(this.#building);
  }

  #run(): void {
    if (this.#building) stopAll(this.#building); // Its files are out of date.
    const [name, ...args] = this.command;
    const building = (this.#building = spawn(name!, [...args, '--message-format=json', '--color', 'never'], { cwd: this.root, stdio: ['ignore', 'pipe', 'pipe'], detached: process.platform !== 'win32' }));
    let stdout = '';
    let stderr = '';
    building.stdout.setEncoding('utf8').on('data', (text: string) => void (stdout += text));
    building.stderr.setEncoding('utf8').on('data', (text: string) => void (stderr += text));
    building.once('error', (error) => {
      if (this.#building === building) this.#building = undefined;
      this.#tell(`${this.command.join(' ')} did not start: ${error.message}`);
    });
    building.once('close', (code) => {
      if (this.#building !== building) return;
      this.#building = undefined;
      const found = problems(this.root, stdout, stderr);
      const reason = code !== 0 && found.length === 0 ? unexplained(stdout, stderr) : undefined;
      // The marks stay: nothing is known of them. The same reason is told once.
      if (reason !== undefined) {
        if (reason !== this.#reason) this.#tell(reason);
        this.#reason = reason;
        return;
      }
      this.#reason = undefined;
      const marked = new Set(found.map(({ file }) => file));
      for (const file of new Set([...this.#marked, ...marked])) {
        const diagnostics = found.filter((problem) => problem.file === file).map(({ line, column, end, severity, message }) => ({
          range: { start: { line, character: column }, end: { line, character: end } },
          severity: severity === 'error' ? 1 : 2,
          source: 'inertia-rsc',
          message,
        }));
        this.send({ method: 'textDocument/publishDiagnostics', params: { uri: pathToFileURL(file).href, diagnostics } });
      }
      this.#marked = marked;
    });
  }

  #tell(message: string): void {
    this.send({ method: 'window/showMessage', params: { type: 1, message: `inertia-rsc: ${message}` } });
  }
}
