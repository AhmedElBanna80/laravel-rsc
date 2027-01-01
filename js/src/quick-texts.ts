// While you develop: a text or a plain attribute that you change in an `.rsx` file is on the page before the Rust app is
// built again. The app's own `build.rs` compiles the file, without cargo. When only texts differ from what the running
// app was built from, the app gets them in a file: see quick_texts.rs. The build follows as always.

import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

/** By module, whose name has what its code is without the texts. */
type Texts = Record<string, string[]>;

/** A `build.rs` can do more than compile `.rsx` files. One that takes longer is not run here again. */
const TOO_LONG = 1_000;
/** So often a `build.rs` is tried. Not after each build: what it writes into `src` would start the next one, without end. */
const TRIES = 2;
/** The app looks for new texts again after 10 ms. */
const SEEN = 15;

const isSame = (one: Texts, other: Texts): boolean => {
  const [modules, others] = [Object.keys(one), Object.keys(other)];
  return modules.length === others.length && modules.every((module) => module in other);
};

const readTexts = (out: string): Texts | undefined => {
  try {
    return JSON.parse(readFileSync(join(out, 'rsx/texts.json'), 'utf8')) as Texts;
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

export class QuickTexts {
  readonly #root: string;
  readonly #work = mkdtempSync(join(tmpdir(), 'inertia-rsc-texts-'));
  /** The app is told where this is. */
  readonly file = join(this.#work, 'texts.json');
  #program: string | undefined;
  /** Of `build.rs` as it is now: it was fit for this, or how often it was not. */
  #tried: { version: string; isFit: boolean; times: number; late: number } | undefined;
  readonly #say: (line: string) => void;
  /** What the newest build has, and what the running app has. */
  #built: Texts | undefined;
  #running: Texts | undefined;

  constructor(root: string, say: (line: string) => void = () => {}) {
    this.#root = root;
    this.#say = say;
  }

  hasBuilt(messages: string): void {
    const script = buildScriptIn(messages, this.#root);
    this.#built = script && readTexts(script.out);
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
      const texts = this.#compile(program);
      tried.isFit = !!texts && JSON.stringify(texts) === JSON.stringify(this.#built);
      if (!tried.isFit && tried.times === TRIES) this.#giveUp();
    }
    return tried.isFit;
  }

  #giveUp(): void {
    this.#say('inertia-rsc: a changed text is on the page after the build, and not before it. Either `build.rs` is slow or makes something else without cargo, or files were saved during the builds. It is tried again when `build.rs` has changed, or after a restart');
  }

  /** What the files have now. `null` when it took too long. */
  #compile(program: string): Texts | null | undefined {
    const { status, error } = spawnSync(program, { cwd: this.#root, env: { ...process.env, OUT_DIR: this.#work, PROFILE: 'debug', CARGO_MANIFEST_DIR: this.#root }, stdio: 'ignore', timeout: TOO_LONG });
    if (error) return null;
    return status === 0 ? readTexts(this.#work) : undefined;
  }

  /** From here on the app has the texts of its build. */
  starts(): void {
    this.#running = this.#built;
    rmSync(this.file, { force: true });
  }

  /** Could the running app be given what has changed? Then it has it when this is done. */
  async give(): Promise<boolean> {
    const running = this.#running;
    if (running === undefined || this.#program === undefined) return false;
    const texts = this.#compile(this.#program);
    if (texts === null) {
      // A busy computer, perhaps. It is tried once more, after the next build. Each time costs a second.
      this.#program = undefined;
      const tried = this.#tried!;
      tried.isFit = false;
      tried.times = ++tried.late < TRIES ? TRIES - 1 : TRIES;
      if (tried.late === TRIES) this.#giveUp();
    }
    if (texts) this.#tried!.late = 0;
    if (!texts || !isSame(texts, running)) return false;
    const changed = Object.entries(texts).flatMap(([module, now]) => {
      const entries = now.flatMap((text, number) => (text === running[module]![number] ? [] : [[number, text] as const]));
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
