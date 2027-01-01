// While you develop: a tag, a text or a plain attribute that you change in an `.rsx` file is on the page before the Rust app is
// built again. The app's own `build.rs` compiles the file, without cargo. When only markup differs from what the running
// app was built from, the app gets it in a file: see quick_markup.rs. The build follows as always.

import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

/** By module, whose name has what its code is without the markup. Each template is JSON that only the app reads. */
type Templates = Record<string, string[]>;

/** A `build.rs` can do more than compile `.rsx` files. One that takes longer is not run here again. */
const TOO_LONG = 1_000;
/** So often a `build.rs` is tried. Not after each build: what it writes into `src` would start the next one, without end. */
const TRIES = 2;
/** The app looks for new templates again after 10 ms. */
const SEEN = 15;

const isSame = (one: Templates, other: Templates): boolean => {
  const [modules, others] = [Object.keys(one), Object.keys(other)];
  return modules.length === others.length && modules.every((module) => module in other);
};

const readTemplates = (out: string): Templates | undefined => {
  try {
    return JSON.parse(readFileSync(join(out, 'rsx/markup.json'), 'utf8')) as Templates;
  } catch {
    return undefined; // For example a release build.
  }
};

/** What `cargo build` says of the app in `root`: its compiled `build.rs`, and the folder that this has written to. */
export function buildScriptIn(messages: string, root: string): { program: string; out: string } | undefined {
  const said = messages.split('\n').flatMap((line) => (/"(compiler-artifact|build-script-executed)"/.test(line) ? [JSON.parse(line)] : []));
  const made = said.find(({ reason, target, manifest_path }) => reason === 'compiler-artifact' && target.kind.includes('custom-build') && resolve(dirname(manifest_path)) === resolve(root));
  const ran = said.find(({ reason, package_id }) => reason === 'build-script-executed' && package_id === made?.package_id);
  return made && ran && { program: made.filenames[0], out: ran.out_dir };
}

export class QuickMarkup {
  readonly #root: string;
  readonly #work = mkdtempSync(join(tmpdir(), 'inertia-rsc-markup-'));
  /** The app is told where this is. */
  readonly file = join(this.#work, 'markup.json');
  /** In milliseconds. A test sets it, so that it does not depend on how busy the computer is. */
  tooLong = TOO_LONG;
  #program: string | undefined;
  /** Of `build.rs` as it is now: it was fit for this, or how often it was not. */
  #tried: { version: string; isFit: boolean; times: number; late: number } | undefined;
  readonly #say: (line: string) => void;
  /** What the newest build has, and what the running app has. */
  #built: Templates | undefined;
  #running: Templates | undefined;

  constructor(root: string, say: (line: string) => void = () => {}) {
    this.#root = root;
    this.#say = say;
  }

  hasBuilt(messages: string): void {
    const script = buildScriptIn(messages, this.#root);
    this.#built = script && readTemplates(script.out);
    this.#program = this.#built && this.#isFit(script!.program) ? script!.program : undefined;
  }

  /** Without cargo it may make something else, for example with a version in a text, or need very long. */
  #isFit(program: string): boolean {
    const made = statSync(program, { throwIfNoEntry: false });
    if (!made) return false; // Removed since, for example by `cargo clean`.
    const version = `${program} ${made.mtimeMs}`;
    if (this.#tried?.version !== version) this.#tried = { version, isFit: false, times: 0, late: 0 };
    const tried = this.#tried;
    // The second time is for a file that was saved between the build and this.
    if (!tried.isFit && tried.times < TRIES) {
      tried.times++;
      const made = this.#compile(program);
      tried.isFit = !!made && JSON.stringify(made) === JSON.stringify(this.#built);
      if (!tried.isFit && tried.times === TRIES) this.#giveUp();
    }
    return tried.isFit;
  }

  #giveUp(): void {
    this.#say('inertia-rsc: changed markup is on the page after the build, and not before it. Either `build.rs` is slow or makes something else without cargo, or files were saved during the builds. It is tried again when `build.rs` has changed, or after a restart');
  }

  /** What the files have now. `null` when it took too long. */
  #compile(program: string): Templates | null | undefined {
    const { status, error } = spawnSync(program, { cwd: this.#root, env: { ...process.env, OUT_DIR: this.#work, PROFILE: 'debug', CARGO_MANIFEST_DIR: this.#root }, stdio: 'ignore', timeout: this.tooLong });
    if (error) return null;
    return status === 0 ? readTemplates(this.#work) : undefined;
  }

  /** From here on the app has the markup of its build. */
  starts(): void {
    this.#running = this.#built;
    rmSync(this.file, { force: true });
  }

  /** Could the running app be given what has changed? Then it has it when this is done. */
  async give(): Promise<boolean> {
    const running = this.#running;
    if (running === undefined || this.#program === undefined) return false;
    const made = this.#compile(this.#program);
    if (made === null) {
      // A busy computer, perhaps. It is tried once more, after the next build. Each time costs a second.
      this.#program = undefined;
      const tried = this.#tried!;
      tried.isFit = false;
      tried.times = ++tried.late < TRIES ? TRIES - 1 : TRIES;
      if (tried.late === TRIES) this.#giveUp();
    }
    if (made) this.#tried!.late = 0;
    if (!made || !isSame(made, running)) return false;
    const changed = Object.entries(made).flatMap(([module, now]) => {
      const entries = now.flatMap((template, number) => (template === running[module]![number] ? [] : [[number, template] as const]));
      return entries.length === 0 ? [] : [[module, Object.fromEntries(entries)] as const];
    });
    // As a whole: the app may read it at any time.
    writeFileSync(`${this.file}.new`, JSON.stringify(Object.fromEntries(changed)));
    renameSync(`${this.file}.new`, this.file);
    await new Promise((done) => setTimeout(done, SEEN));
    return running === this.#running;
  }

  end(): void {
    rmSync(this.#work, { recursive: true, force: true });
  }
}
