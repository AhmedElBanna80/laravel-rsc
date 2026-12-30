// A language server for `.rsx` files: `inertia-rsc lsp`. It speaks the Language Server Protocol
// over its input and output, so any editor that knows the protocol can start it.

import { type ChildProcess } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { Analyzer } from './analyzer.js';
import { components, find, problems, signature, tagAt, unexplained, type Component } from './editor.js';
import { format, FormatError, optionsFor } from './format.js';
import { listen, write, type Message } from './messages.js';
import { startGroup, stopGroup } from './process-group.js';
import { rustView } from './rust-view.js';

type Position = { line: number; character: number };
type Params = {
  textDocument: { uri: string; text: string };
  position: Position;
  contentChanges: { text: string }[];
  changes: { uri: string; type?: number }[];
  context?: object;
  capabilities?: { textDocument?: object; workspace?: { didChangeWatchedFiles?: { dynamicRegistration?: boolean } } };
  /** `build`: the command that compiles the app, such as `cargo build -p shop`. `rustAnalyzer`: where it is, or `false` for none. */
  initializationOptions?: { build?: string; rustAnalyzer?: string | false } | null;
};

type Item = { label: string; kind?: number; sortText?: string; data?: unknown };
/** Fields go first. To rust-analyzer `{film.}` is a block without a value, for which it prefers `clone`. */
const FIELD = 5;

/** Without these it does not see that a `.rs` file has changed. The extension for VS Code asks for them itself, for older versions. */
const WATCHED = ['**/*.rs', '**/*.rsx', '**/Cargo.toml', '**/client-props.json'];

/** How long rust-analyzer stays without an open `.rsx` file. */
const UNUSED = 5 * 60_000;
/** Files are often saved together. */
const TOGETHER = 200;
/** How often rust-analyzer is started again for an app after it has stopped by itself. */
const RESTARTS = 3;

export function serve(input: NodeJS.ReadableStream = process.stdin, output: NodeJS.WritableStream = process.stdout): void {
  const texts = new Map<string, string>();
  const checks = new Map<string, Check>();
  let command = ['cargo', 'build'];

  let rustAnalyzer: string | false = 'rust-analyzer';
  let capabilities: Params['capabilities'];
  let watches = false;
  /** One for each app, from the first letter that is typed or the first question. It takes gigabytes. */
  const analyzers = new Map<string, Analyzer>();
  const restarts = new Map<string, number>();
  const unused = new Map<string, ReturnType<typeof setTimeout>>();

  const send = (message: object) => write(output, message as Message);
  const analyzerOf = (uri: string) => {
    const root = appOf(uri);
    if (root === undefined || rustAnalyzer === false) return undefined;
    if (!analyzers.has(root)) {
      // Not a window in the way: all else works without it.
      const onEnd = (reason: string, worked: boolean) => {
        const before = restarts.get(root) ?? 0;
        if (worked && before < RESTARTS) {
          restarts.set(root, before + 1);
          analyzers.delete(root); // The next letter or question starts another one.
          return send({ method: 'window/logMessage', params: { type: 2, message: `inertia-rsc: rust-analyzer stopped, and starts again when it is needed. ${reason}` } });
        }
        send({ method: 'window/logMessage', params: { type: 2, message: `inertia-rsc: no suggestions for Rust, because rust-analyzer does not run. \`rustup component add rust-analyzer rust-src\` installs it. ${reason}` } });
      };
      const analyzer = new Analyzer(root, rustAnalyzer, command, capabilities, onEnd);
      analyzers.set(root, analyzer);
      for (const [other, text] of texts) if (appOf(other) === root) analyzer.show(fileURLToPath(other), text);
    }
    return analyzers.get(root);
  };
  /** What rust-analyzer says of this place, when it is Rust and not markup. */
  const askRust = (method: string, { textDocument: { uri }, position, context }: Params) => {
    const text = texts.get(uri);
    if (text === undefined || !rustView(text).isRust(offsetOf(text, position))) return undefined;
    return analyzerOf(uri)?.ask(method, fileURLToPath(uri), position, context && { context });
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
    initialize: ({ initializationOptions, capabilities: able }) => {
      capabilities = able && { textDocument: able.textDocument };
      watches = able?.workspace?.didChangeWatchedFiles?.dynamicRegistration === true;
      rustAnalyzer = initializationOptions?.rustAnalyzer ?? rustAnalyzer;
      const build = initializationOptions?.build?.trim();
      if (build) command = build.split(/\s+/);
      return {
        serverInfo: { name: 'inertia-rsc' },
        capabilities: {
          textDocumentSync: { openClose: true, change: 1, save: true },
          definitionProvider: true,
          hoverProvider: true,
          documentFormattingProvider: true,
          completionProvider: { triggerCharacters: ['<', ' ', '.', ':'], resolveProvider: true },
        },
      };
    },
    shutdown: () => null,
    'textDocument/definition': (params) => {
      const rust = askRust('textDocument/definition', params);
      if (rust) return rust;
      const here = at(params);
      const to = here?.tag.on === 'name' ? find(here.all, here.tag.name, here.file) : undefined;
      if (!to) return null;
      const start = { line: to.line, character: to.column };
      return { uri: pathToFileURL(to.file).href, range: { start, end: start } };
    },
    'textDocument/hover': (params) => {
      const rust = askRust('textDocument/hover', params);
      if (rust) return rust;
      const here = at(params);
      const component = here && find(here.all, here.tag.name, here.file);
      if (!component) return null;
      const prop = component.props.find(({ name }) => name === here.tag.attribute);
      if (here.tag.on === 'name') return shown(signature(component));
      return here.tag.on === 'attribute' && prop ? shown(`${prop.name}${prop.optional ? '?' : ''}: ${prop.type}`) : null;
    },
    'textDocument/completion': async (params) => {
      const here = at(params);
      // `<` alone can be a tag that is just starting.
      if (!(here?.tag.on === 'name' && here.tag.name === '')) {
        const uri = params.textDocument.uri;
        const asked = askRust('textDocument/completion', params);
        if (asked) {
          const found = await asked;
          // It is still reading the app: the editor asks again with the next letter.
          if (!found) return { isIncomplete: analyzerOf(uri)?.loading ?? false, items: [] };
          const { items, isIncomplete = false } = Array.isArray(found) ? { items: found as Item[] } : (found as { items: Item[]; isIncomplete?: boolean });
          return { isIncomplete, items: items.map((item) => ({ ...item, sortText: `${item.kind === FIELD ? 0 : 1}${item.sortText ?? item.label}`, data: { app: uri, own: item.data } })) };
        }
      }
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
    'textDocument/formatting': ({ textDocument: { uri } }) => {
      const text = texts.get(uri);
      if (text === undefined) return null;
      try {
        const newText = format(text, optionsFor(dirname(fileURLToPath(uri))));
        return newText === text ? [] : [{ range: { start: { line: 0, character: 0 }, end: { line: text.split('\n').length, character: 0 } }, newText }];
      } catch (error) {
        // With format on save this is every save of a file that is not finished: no window for it.
        if (!(error instanceof FormatError)) throw error;
        send({ method: 'window/logMessage', params: { type: 2, message: `inertia-rsc: not formatted: ${error.message}` } });
        return null;
      }
    },
    'completionItem/resolve': async (params) => {
      const { data, ...item } = params as unknown as Item;
      const { app, own } = (data ?? {}) as { app?: string; own?: unknown };
      if (app === undefined) return params;
      return (await analyzerOf(app)?.resolve({ ...item, data: own })) ?? item;
    },
  };
  const notices: Record<string, (params: Params) => void> = {
    initialized: () => {
      if (!watches) return;
      const watchers = WATCHED.map((globPattern) => ({ globPattern }));
      send({ id: 'files', method: 'client/registerCapability', params: { registrations: [{ id: 'files', method: 'workspace/didChangeWatchedFiles', registerOptions: { watchers } }] } });
    },
    'textDocument/didOpen': ({ textDocument: { uri, text } }) => {
      const first = ![...texts.keys()].some((other) => appOf(other) === appOf(uri));
      texts.set(uri, text);
      const root = appOf(uri);
      if (root !== undefined) {
        clearTimeout(unused.get(root));
        analyzers.get(root)?.show(fileURLToPath(uri), text);
      }
      if (first) check(uri);
    },
    'textDocument/didChange': ({ textDocument: { uri }, contentChanges }) => {
      const text = contentChanges.at(-1)?.text;
      if (text === undefined) return;
      texts.set(uri, text);
      analyzerOf(uri)?.show(fileURLToPath(uri), text);
    },
    'textDocument/didClose': ({ textDocument: { uri } }) => {
      texts.delete(uri);
      const root = appOf(uri);
      const analyzer = root === undefined ? undefined : analyzers.get(root);
      if (root === undefined || !analyzer) return;
      analyzer.show(fileURLToPath(uri)); // What was not saved is gone.
      if ([...texts.keys()].some((other) => appOf(other) === root)) return;
      const stop = () => (analyzers.get(root)?.stop(), analyzers.delete(root));
      unused.set(root, setTimeout(stop, UNUSED).unref());
    },
    'textDocument/didSave': ({ textDocument: { uri } }) => check(uri),
    'workspace/didChangeWatchedFiles': ({ changes }) => {
      for (const { uri } of changes) if (!uri.endsWith('.rsx') && !isBuilt(uri)) check(uri); // A saved `.rsx` file is told of as well.
      const known = changes.filter(({ uri }) => appOf(uri) !== undefined);
      for (const analyzer of analyzers.values()) analyzer.changed(known, (uri) => texts.has(uri));
    },
    exit: () => {
      checks.forEach((check) => check.stop());
      analyzers.forEach((analyzer) => analyzer.stop());
      process.exit();
    },
  };

  listen(input, (message) => {
    if (message) void hear(message);
    else send({ id: null, error: { code: -32700, message: 'this is not JSON' } });
  });
  // The editor is gone.
  input.on('end', () => notices.exit!({} as Params));
  for (const signal of ['SIGTERM', 'SIGINT', 'SIGHUP'] as const) process.once(signal, () => notices.exit!({} as Params));

  async function hear({ id, method = '', params: any }: Message): Promise<void> {
    const params = any as Params;
    if (id === undefined) {
      try {
        notices[method]?.(params);
      } catch (error) {
        send({ method: 'window/logMessage', params: { type: 1, message: `inertia-rsc: ${method}: ${(error as Error).message}` } });
      }
      return;
    }
    if (method === '') return; // The editor's answer to what was asked above.
    const answer = answers[method];
    if (!answer) return send({ id, error: { code: -32601, message: `${method} is not known` } });
    try {
      send({ id, result: (await answer(params)) ?? null });
    } catch (error) {
      send({ id, error: { code: -32603, message: (error as Error).message } });
    }
  }
}

const shown = (code: string) => ({ contents: { kind: 'markdown', value: `\`\`\`tsx\n${code}\n\`\`\`` } });
const names = (all: Component[]) => [...new Map(all.map((component) => [component.name, component])).values()];

/** What a build writes is no reason for another one. */
function isBuilt(uri: string): boolean {
  const root = appOf(uri);
  return root !== undefined && fileURLToPath(uri).slice(root.length).includes(`${sep}target${sep}`);
}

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
    if (this.#building) stopGroup(this.#building);
  }

  #run(): void {
    if (this.#building) stopGroup(this.#building); // Its files are out of date.
    const [name, ...args] = this.command;
    const building = (this.#building = startGroup(name!, [...args, '--message-format=json', '--color', 'never'], this.root));
    let stdout = '';
    let stderr = '';
    building.stdout!.setEncoding('utf8').on('data', (text: string) => void (stdout += text));
    building.stderr!.setEncoding('utf8').on('data', (text: string) => void (stderr += text));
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
