// While you develop: builds the Rust app when its files change, starts it again, and
// tells the browser to fetch the page. What the visitor typed and opened stays.

import { spawn, type ChildProcess } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';

import { normalizePath, type ViteDevServer } from 'vite';

import { QuickMarkup } from './quick-markup.js';

export const CHANGED = 'inertia-rsc:rust';
/** For a server that does not say that it is running. */
const START = 5_000;

/** `cargo run -p shop -- serve` is built with `cargo build -p shop`. */
export function buildCommand(serve: string): string[] {
  const words = serve.trim().split(/\s+/);
  const end = words.indexOf('--');
  const [cargo, run, ...options] = end < 0 ? words : words.slice(0, end);
  if (cargo !== 'cargo' || run !== 'run') throw new Error(`inertia-rsc: \`serve\` must start with \`cargo run\`, such as \`cargo run -- serve\`. It is \`${serve}\`.`);
  return ['cargo', 'build', ...options];
}

/** What the build of the app reads. `root` is the app's folder, `props` its `client-props.json`. */
export function isRustFile(path: string, root: string, props: string): boolean {
  const file = normalizePath(path);
  const within = file.startsWith(`${root}/`) ? file.slice(root.length + 1) : undefined;
  if (file === props) return true;
  return within !== undefined && !/(^|\/)(target|node_modules)\//.test(within) && /(\.rsx|\.mdx|\.rs|(^|\/)Cargo\.toml|^database\/.*\.sql)$/.test(within);
}

/**
 * The first error in what cargo wrote, without the lines about the other crates. An error in
 * compiled markup names the `.rsx` file, which has the same line numbers.
 */
export function firstError(output: string, root: string): string {
  const lines = output.split('\n');
  const start = lines.findIndex((line) => /^\s*error/.test(line));
  if (start < 0) return output.trim();
  const rest = lines.slice(start);
  const end = rest.findIndex((line, at) => at > 0 && /^(error|warning)/.test(line));
  return (end < 0 ? rest : rest.slice(0, end))
    .join('\n')
    .replace(/\S*[\\/]out[\\/]rsx[\\/](\S+)\.rs:(\d+):\d+/g, (all, name: string, line: string) => {
      const file = `resources/rsx/${normalizePath(name)}`;
      const source = existsSync(join(root, `${file}.mdx`)) ? `${file}.mdx` : `${file}.rsx`;
      return existsSync(join(root, source)) ? `${source}:${line}` : all;
    })
    .trim();
}

/** What a build that succeeded warns about, without the lines about what cargo does. */
export function warningsIn(output: string): string {
  const lines = output.split(/\r?\n/).filter((line) => !/^ +[A-Z][a-z]+ /.test(line));
  const start = lines.findIndex((line) => line.startsWith('warning'));
  return start < 0 ? '' : lines.slice(start).join('\n').trim();
}

/** The program that `cargo build` made, from its messages. `undefined` when there are several: only `cargo run` knows which. */
export function programIn(messages: string): string | undefined {
  const made = messages.split('\n').flatMap((line) => {
    if (!line.includes('"compiler-artifact"')) return [];
    const { target, executable } = JSON.parse(line) as { target: { kind: string[] }; executable: string | null };
    return executable && target.kind.includes('bin') ? [executable] : [];
  });
  return made.length === 1 ? made[0] : undefined;
}

const seconds = (ms: number) => `${(ms / 1000).toFixed(1)} s`;

export function serveRust(server: ViteDevServer, serve: string, props: string): void {
  const { root, logger } = server.config;
  const build = buildCommand(serve);
  const command = serve.trim().split(/\s+/);
  const dashes = command.indexOf('--');
  const options = dashes < 0 ? [] : command.slice(dashes + 1); // For the app itself.
  let app: ChildProcess | undefined;
  let building: ChildProcess | undefined;
  let soon: ReturnType<typeof setTimeout> | undefined;
  let again = false;
  let newest = 0; // How many builds have succeeded.
  let closed = false;
  let stopping = false;
  // `cargo run` builds too, so it starts nothing while the files have a mistake. Then the program of the last good build
  // runs, without what Cargo's own settings give to `cargo run`.
  let program: string | undefined;
  let hasMistake = false;
  const quick = new QuickMarkup(root, (line) => logger.info(line, { timestamp: true }));
  let isReady = false;
  const isRunning = () => app !== undefined && app.exitCode === null && app.signalCode === null;

  const run = ([name, ...args]: string[], stdio: 'pipe' | ['inherit', 'pipe', 'pipe']) => spawn(name!, args, { cwd: root, stdio, env: { ...process.env, INERTIA_RSC_MARKUP: quick.file } });

  const stop = () =>
    new Promise<void>((resolve) => {
      isReady = false;
      if (!isRunning()) return resolve();
      const old = app!;
      old.once('exit', () => resolve());
      old.kill();
      // It waits for open connections, and you wait for the change.
      setTimeout(() => old.kill('SIGKILL'), 300).unref();
    });

  const tell = () => server.ws.send({ type: 'custom', event: CHANGED });

  const start = () =>
    new Promise<void>((resolve) => {
      let runs = false;
      let late = false;
      const direct = hasMistake && program !== undefined;
      quick.starts();
      isReady = false;
      const started = (app = run(direct ? [program!, ...options] : command, ['inherit', 'pipe', 'pipe']));
      started.once('error', (error) => logger.error(`inertia-rsc: ${error.message}`));
      started.once('exit', () => {
        resolve();
        if (!direct) startAfterMistake();
      });
      for (const [from, to] of [[started.stdout!, process.stdout], [started.stderr!, process.stderr]] as const) {
        from.on('data', (text: Buffer) => {
          to.write(text);
          if (runs || !/running (at|on)/i.test(String(text))) return;
          runs = true;
          if (started === app) isReady = true;
          resolve();
          // The page was told before, and nobody answered it.
          if (late && started === app && !closed && !hasMistake) tell();
        });
      }
      // Another app may say nothing when it runs.
      setTimeout(() => {
        late = true;
        resolve();
      }, START).unref();
    });

  /** A mistake was saved while the app restarted. */
  const startAfterMistake = () => {
    if (hasMistake && program !== undefined && !closed && !stopping && !building && !isRunning()) void start();
  };

  let warned = '';
  const rebuild = () => {
    building?.kill(); // Its files are out of date.
    const began = Date.now();
    if (again) logger.info('inertia-rsc: building the Rust app', { timestamp: true });
    again = true;
    const current = (building = run([...build, '--color', 'never', '--message-format=json-render-diagnostics'], 'pipe'));
    let output = '';
    let messages = '';
    current.stdout!.setEncoding('utf8').on('data', (text: string) => void (messages += text));
    current.stderr!.on('data', (text: Buffer) => void (output += String(text)));
    current.once('error', (error) => logger.error(`inertia-rsc: ${error.message}`));
    current.once('close', async (code) => {
      if (closed || building !== current) return;
      building = undefined;
      hasMistake = code !== 0;
      if (hasMistake) {
        const message = firstError(output, root);
        logger.error(`inertia-rsc: the Rust app does not compile\n${message}`);
        server.ws.send({ type: 'error', err: { message, stack: '', plugin: 'inertia-rsc' } });
        startAfterMistake();
        return;
      }
      // Cargo repeats them for each build. Once is enough, until there are others.
      const warnings = warningsIn(output);
      if (warnings && warnings !== warned) logger.warn(warnings);
      warned = warnings;
      const first = app === undefined;
      const built = Date.now();
      const mine = ++newest;
      program = programIn(messages);
      quick.hasBuilt(messages);
      stopping = true;
      await stop();
      stopping = false;
      // Another build may have ended meanwhile. That one starts the app: of two, one would never be stopped again.
      if (closed || building || mine !== newest) return;
      await start();
      if (first || closed || hasMistake || mine !== newest) return; // The page shows the mistake.
      logger.info(`inertia-rsc: the Rust app is new: built in ${seconds(built - began)}, started in ${seconds(Date.now() - built)}`, { timestamp: true });
      tell();
    });
  };

  let onlyMarkup = true;
  const changed = (path: string) => {
    if (!isRustFile(path, normalizePath(root), props)) return;
    onlyMarkup &&= /\.(rsx|mdx)$/.test(path);
    clearTimeout(soon);
    // An editor may write several files.
    soon = setTimeout(async () => {
      const began = performance.now();
      const given = onlyMarkup && isReady && isRunning() ? quick.give().catch(() => false) : undefined; // Such as a full disk. The build follows.
      onlyMarkup = true;
      rebuild();
      // The browser takes the message about a mistake away when it is told.
      if (!(await given) || closed || !isReady || hasMistake) return;
      tell();
      logger.info(`inertia-rsc: the new markup is on the page after ${Math.round(performance.now() - began)} ms, and the build follows`, { timestamp: true });
    }, 30);
  };
  for (const event of ['add', 'change', 'unlink'] as const) server.watcher.on(event, changed);

  const end = () => {
    closed = true;
    clearTimeout(soon);
    quick.end();
    building?.kill();
    app?.kill();
  };
  server.httpServer?.once('close', end);
  process.once('exit', end);
  rebuild();
}
