// Asks rust-analyzer about the Rust in `.rsx` files, which it does not read itself. It gets the view of each
// (rust-view.ts) under the name `page.rsx.rs`, a file that is only in its memory, and `rsx_mod!(page);` as a
// module with that file.

import { type ChildProcess } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { filesIn } from './editor.js';
import { listen, write, type Message } from './messages.js';
import { startGroup, stopGroup } from './process-group.js';
import { rustView } from './rust-view.js';

type Position = { line: number; character: number };
type Change = { uri: string; type?: number };

/** Its files changed while it was thinking, or it was asked something newer: ask again. */
const AGAIN = new Set([-32801, -32802]);
/** A file that was there before. The others are created and removed. */
const CHANGED = 2;
const VIEW = /\.rsx\.rs$/;

const readIfThere = (file: string) => {
  try {
    return readFileSync(file, 'utf8');
  } catch {
    return undefined; // Removed a moment ago.
  }
};

/** `rsx_mod!(pub venues::card);` with the view of that file. One without an `.rsx` file, such as Markdown, stays. */
export function withViews(rust: string, root: string): string {
  return rust.replace(/\b(?:inertia_rsc\s*::\s*)?rsx_mod!\s*[({[]\s*(pub(?:\s*\([^)]*\))?\s+)?(\w+(?:\s*::\s*\w+)*)\s*[)}\]]\s*;?/g, (all: string, visible: string | undefined, path: string) => {
    const names = path.split('::').map((name) => name.trim());
    const file = join(root, 'resources/rsx', `${names.join('/')}.rsx`);
    if (!existsSync(file)) return all;
    // What follows stays on its line.
    return `#[path = ${JSON.stringify(`${file.replaceAll('\\', '/')}.rs`)}] ${visible ?? ''}mod ${names.at(-1)};${'\n'.repeat(all.split('\n').length - 1)}`;
  });
}

export class Analyzer {
  #process: ChildProcess;
  #waiting = new Map<number, (answer: Message) => void>();
  #lastId = 0;
  #version = 0;
  /** What it has been told of, by address. */
  #open = new Map<string, string>();
  /** What it is to hear once it has answered the first question. Before that it would stop. */
  #early: { method: string; params: object }[] | undefined = [];
  /** It has read the whole app. */
  #ready = false;
  #gone = false;

  constructor(
    readonly root: string,
    program: string,
    build: string[],
    capabilities: { textDocument?: object } | undefined,
    /** Called once when it has ended by itself, with the reason and whether it had worked before. */
    onEnd: (reason: string, worked: boolean) => void,
  ) {
    const child = (this.#process = startGroup(program, [], root, 'pipe'));
    let said = '';
    child.stderr!.setEncoding('utf8').on('data', (text: string) => void (said = (said + text).slice(-2000)));
    child.stdin!.on('error', () => {}); // It has ended, and that is told below.
    const end = (reason: string) => {
      if (this.#gone) return;
      this.#gone = true;
      this.#waiting.forEach((answer) => answer({}));
      this.#waiting.clear();
      onEnd(reason, this.#ready);
    };
    child.once('error', (error) => end(error.message));
    child.once('close', () => end(said.trim().split('\n').at(-1) ?? ''));
    listen(child.stdout!, (message) => message && this.#hear(message));

    void this.#send('initialize', {
      processId: process.pid,
      rootUri: pathToFileURL(root).href,
      capabilities: {
        ...capabilities,
        // The editor tells which files change. Its own watching can take minutes to start on a Mac.
        workspace: { didChangeWatchedFiles: { dynamicRegistration: true, relativePatternSupport: true } },
        general: { positionEncodings: ['utf-16'] },
        experimental: { serverStatusNotification: true },
      },
      initializationOptions: {
        linkedProjects: [join(root, 'Cargo.toml')],
        // Errors come from the build itself. With the same command nothing is built twice.
        checkOnSave: false,
        cachePriming: { enable: false },
        cargo: { buildScripts: { overrideCommand: [...build, '--message-format=json'] } },
      },
    }).then(() => {
      const early = this.#early!;
      this.#early = undefined;
      this.#tell('initialized', {});
      for (const { method, params } of early) this.#tell(method, params);
    });
    for (const file of filesIn(join(root, 'resources/rsx'), /\.rsx$/)) this.show(file);
    this.#showAllRust();
  }

  /** An `.rsx` file, with the text that is in the editor now. */
  show(file: string, text = readIfThere(file)): void {
    if (text !== undefined) this.#put(`${file}.rs`, rustView(text).text);
  }

  /** Files on disk. `typed`: those that the editor has open. */
  changed(changes: Change[], typed: (uri: string) => boolean): void {
    const others: Change[] = [];
    let modules = false;
    for (const change of changes) {
      const file = fileURLToPath(change.uri);
      if (relative(this.root, file).startsWith('..')) continue;
      if (!file.endsWith('.rsx')) others.push(change);
      else if (!typed(change.uri)) this.show(file);
      if (file.endsWith('.rs')) this.#showRust(file);
      // `rsx_mod!` can be there before its file is.
      if (file.endsWith('.rsx') && change.type !== CHANGED) modules = true;
    }
    if (modules) this.#showAllRust();
    if (others.length > 0) this.#tell('workspace/didChangeWatchedFiles', { changes: others });
  }

  /** An answer about a place, or nothing when there is none yet. `more` belongs to the question. */
  async ask(method: string, file: string, position: Position, more: object = {}): Promise<unknown> {
    if (!this.#ready) return undefined;
    return this.#again(method, { ...more, textDocument: { uri: pathToFileURL(`${file}.rs`).href }, position });
  }

  /** The rest of a suggestion, such as the `use` line that it needs. */
  resolve(item: object): Promise<unknown> {
    return this.#again('completionItem/resolve', item);
  }

  /** It is still reading the app. */
  get loading(): boolean {
    return !this.#ready && !this.#gone;
  }

  stop(): void {
    this.#gone = true;
    stopGroup(this.#process);
  }

  async #again(method: string, params: object): Promise<unknown> {
    for (let tries = 0; tries < 20; tries++) {
      const { result, error } = await this.#send(method, params);
      if (!error) return inMarkup(result);
      if (!AGAIN.has(error.code)) return undefined;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    return undefined;
  }

  #showAllRust(): void {
    for (const file of filesIn(join(this.root, 'src'), /\.rs$/)) this.#showRust(file);
  }

  #showRust(file: string): void {
    const text = readIfThere(file);
    if (text === undefined) return;
    const shown = withViews(text, this.root);
    // The others it reads from the disk.
    if (shown !== text || this.#open.has(pathToFileURL(file).href)) this.#put(file, shown);
  }

  #put(file: string, text: string): void {
    const uri = pathToFileURL(file).href;
    const before = this.#open.get(uri);
    if (before === text) return;
    this.#open.set(uri, text);
    const version = ++this.#version;
    if (before === undefined) this.#tell('textDocument/didOpen', { textDocument: { uri, languageId: 'rust', version, text } });
    else this.#tell('textDocument/didChange', { textDocument: { uri, version }, contentChanges: [{ text }] });
  }

  #hear({ id, method, params, result, error }: Message): void {
    if (method === 'experimental/serverStatus') this.#ready ||= (params as { quiescent: boolean }).quiescent;
    // It asks for settings, and to be told of files. Its own are used, and it is told anyway.
    else if (method !== undefined && id !== undefined) write(this.#process.stdin!, { id, result: method === 'workspace/configuration' ? (params as { items: unknown[] }).items.map(() => null) : null });
    else if (typeof id === 'number') {
      this.#waiting.get(id)?.({ result, error });
      this.#waiting.delete(id);
    }
  }

  #send(method: string, params: object): Promise<Message> {
    if (this.#gone) return Promise.resolve({});
    const id = ++this.#lastId;
    return new Promise((resolve) => {
      this.#waiting.set(id, resolve);
      write(this.#process.stdin!, { id, method, params });
    });
  }

  #tell(method: string, params: object): void {
    if (this.#early) this.#early.push({ method, params });
    else if (!this.#gone) write(this.#process.stdin!, { method, params });
  }
}

/** The same with the addresses of the `.rsx` files, where the editor is to go. */
function inMarkup(result: unknown): unknown {
  for (const place of [result].flat() as ({ uri?: string; targetUri?: string } | null | undefined)[]) {
    if (typeof place?.uri === 'string') place.uri = place.uri.replace(VIEW, '.rsx');
    if (typeof place?.targetUri === 'string') place.targetUri = place.targetUri.replace(VIEW, '.rsx');
  }
  return result;
}
