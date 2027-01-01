// `npx inertia-rsc@latest upgrade`: brings an app to the version of this package. The version is in package.json and in
// Cargo.toml, for two crates, and all must agree. It changes only the versions. What has to be changed by hand comes from `CHANGES`.

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';

import { LARAVEL, SKILL, type Outcome } from './init.js';
import type { Own } from './doctor.js';

/** What an app must change itself, from the version on that needs it. Add to it with each change that can stop an app. The newest is last. */
export const CHANGES: { version: string; change: string }[] = [
  { version: '1.11.0', change: 'Objects that an action takes or returns are compared with the type of the component, field by field. Their structs need `#[inertia_rsc::typescript]`, and a difference stops `cargo build`.' },
  { version: '1.14.0', change: '`Node::Text`, and the names in `ElementType` and `ClientReference`, hold a `Cow`. Code that builds these by hand needs `.into()`.' },
  { version: '1.16.0', change: 'A function with `#[stored_page]` no longer takes `Consent`, because its page is the same for everyone. Read it in a part inside `<Suspense>`: `let consent: Consent = connection().await.extract().await?`.' },
  { version: '1.22.0', change: '`export_pages` stops at a page whose first HTML failed, and names it. Before, the page was written without it.' },
  {
    version: '1.24.0',
    change: 'An enum with `#[typescript]` and without data goes to a client component by itself. Take out your own `impl Accepts<ts::string>` for such an enum, or for a reference to it, where Rust says "conflicting implementations".',
  },
];

const CRATES = ['inertia-rsc', 'inertia-rsc-build'];
/** React's decoder must be of the very version of React. */
const REACT = ['react', 'react-dom', 'react-server-dom-webpack'];
/** Cargo also takes `1.13`. */
const VERSION = /^[\^~=\s]*(\d+(?:\.\d+){0,2})$/;

/** Less than 0 when `a` is older than `b`. */
export function compare(a: string, b: string): number {
  const [left, right] = [a, b].map((version) => [...version.split('.').map(Number), 0, 0].slice(0, 3));
  return left!.map((part, at) => part - right![at]!).find((difference) => difference !== 0) ?? 0;
}

/** The versions of some packages in a file: each has where the version is, and the version as it is written. */
type Place = { name: string; at: number; written: string };

/** In the dependencies of package.json. */
export function inPackageJson(text: string, names: string[]): Place[] {
  const tables = [...text.matchAll(/"(?:dev|optional|peer)?[dD]ependencies"\s*:\s*\{([^}]*)\}/dg)];
  return tables.flatMap((table) =>
    [...table[1]!.matchAll(/"([^"]+)"\s*:\s*"([^"]*)"/dg)]
      .filter((found) => names.includes(found[1]!))
      .map((found) => ({ name: found[1]!, at: table.indices![1]![0] + found.indices![2]![0], written: found[2]! })));
}

/** In the dependencies of Cargo.toml, not in `[patch.…]`. One without a version, such as a folder, has `at: -1` and what is there instead. */
export function inCargoToml(text: string, names: string[]): Place[] {
  const places: Place[] = [];
  let table = '';
  let start = 0;
  /** A table for one crate, `[dependencies.inertia-rsc]`, and its lines until there is a version. */
  let own: { name: string; lines: string[] } | undefined;
  const close = () => {
    if (own) places.push({ name: own.name, at: -1, written: own.lines.join(', ') || 'nothing' });
    own = undefined;
  };
  for (const line of text.split('\n')) {
    const header = /^\s*\[([^\]]+)\]/.exec(line);
    if (header) {
      close();
      table = header[1]!.trim();
      const name = /^(?:.*\.)?(?:build-|dev-)?dependencies\.([\w-]+)$/.exec(table)?.[1];
      if (name && names.includes(name) && !table.startsWith('patch')) own = { name, lines: [] };
    }
    // `inertia-rsc.features = […]` stands next to a line with the version, or with the workspace.
    const key = /^\s*([\w-]+)((?:\.(?:version|workspace|path|git))?\s*=\s*)(.*?)\s*$/d.exec(line);
    const add = (name: string, found: RegExpExecArray) => places.push({ name, at: start + key!.indices![3]![0] + found.indices![1]![0], written: found[1]! });
    if (key && own) {
      const found = key[1] === 'version' && /^["']([^"']*)["']/d.exec(key[3]!);
      if (found) {
        add(own.name, found);
        own = undefined;
      } else own.lines.push(line.trim());
    } else if (key && names.includes(key[1]!) && /^(?:.*\.)?(?:build-|dev-)?dependencies$/.test(table) && !table.startsWith('patch')) {
      // `inertia-rsc = "1.0.0"`, or `inertia-rsc = { version = "1.0.0" }`.
      const found = /^(?:["']|\{[^}]*?\bversion\s*=\s*["'])([^"']*)["']/d.exec(key[3]!);
      if (found) add(key[1]!, found);
      else places.push({ name: key[1]!, at: -1, written: /\.workspace/.test(key[2]!) ? 'workspace = true' : key[3]! });
    }
    start += line.length + 1;
  }
  close();
  return places;
}

/** `inertia-rsc.workspace = true`, or `inertia-rsc = { workspace = true }`. */
const isShared = ({ at, written }: Place) => at < 0 && /\bworkspace\s*=\s*true\b/.test(written);

export type Upgrade = Outcome & { from: string; byHand: string[] };

/** Changes the app in `root`. Throws, before it changes anything, when it cannot. */
export function upgrade(root: string, own: Own): Upgrade {
  const to = own.version;
  const read = (file: string) => (existsSync(join(root, file)) ? readFileSync(join(root, file), 'utf8') : undefined);
  const cargo = read('Cargo.toml');
  const json = read('package.json');
  if (cargo === undefined || json === undefined) throw new Error('This folder has no Cargo.toml and package.json. Run this in the folder of a Laravel Rust app.');
  const workspace = above(root);
  const shared = workspace && readFileSync(workspace, 'utf8');
  const asked = (text: string) => inCargoToml(text, ['laravel-rust']);
  const [framework] = asked(cargo);
  const laravel = VERSION.exec((framework && isShared(framework) ? asked(shared ?? '').find((place) => !isShared(place)) : framework)?.written ?? '')?.[1];
  if (laravel !== undefined && laravel !== LARAVEL && !laravel.startsWith(`${LARAVEL}.`)) {
    throw new Error(`inertia-rsc ${to} needs laravel-rust ${LARAVEL}, and the app asks for ${laravel}. Upgrade the app first: https://laravel.com/rust/docs/upgrade`);
  }

  const files = [{ file: 'package.json', text: json, places: inPackageJson(json, ['inertia-rsc', ...REACT]) }];
  const crates = inCargoToml(cargo, CRATES);
  if (crates.length === 0) throw new Error('Cargo.toml does not have inertia-rsc yet. `npx inertia-rsc init` adds it.');
  if (!files[0]!.places.some(({ name }) => name === 'inertia-rsc')) throw new Error(`package.json does not have inertia-rsc. Add it: npm install --save-exact inertia-rsc@${to}`);
  files.push({ file: 'Cargo.toml', text: cargo, places: crates.filter((place) => !isShared(place)) });
  // Then the version is in the workspace, whose file can be this one.
  if (workspace && shared && crates.some(isShared) && relative(root, workspace) !== 'Cargo.toml') {
    files.push({ file: relative(root, workspace).replaceAll('\\', '/'), text: shared, places: inCargoToml(shared, CRATES).filter((place) => !isShared(place)) });
  }

  const left: string[] = [];
  const older: string[] = [];
  const writes = new Map<string, string>();
  for (const { file, text, places } of files) {
    let after = text;
    for (const { name, at, written } of [...places].sort((a, b) => b.at - a.at)) {
      const version = at < 0 ? undefined : VERSION.exec(written)?.[1];
      const isOurs = !REACT.includes(name);
      const wanted = isOurs ? to : own.peerDependencies[name]!;
      if (version === undefined) {
        if (isOurs) left.push(`${file} asks for ${name} with ${written}, and not by its version. Bring that to ${to} yourself.`);
        else if (written !== wanted) left.push(`${file} asks for ${name} ${written}. It must be exactly ${wanted}.`);
        continue;
      }
      if (isOurs) older.push(version);
      // Exactly this one: with `^`, npm would take a newer one than that of the crates.
      const change = file === 'package.json' ? wanted : `=${wanted}`;
      if (written !== change) after = after.slice(0, at) + change + after.slice(at + written.length);
    }
    if (after !== text) writes.set(file, after);
  }
  const newer = older.find((version) => compare(version, to) > 0);
  if (newer) throw new Error(`This app has inertia-rsc ${newer}, which is newer than ${to}, the version of this command.`);

  const unsaved = uncommitted(root, [...writes.keys()]);
  if (unsaved.length > 0) throw new Error(`Commit or undo your changes in ${unsaved.join(' and ')} first, so that you can see what this command changes.`);

  const from = older.sort(compare)[0] ?? to;
  const skill = read(SKILL);
  const guide = readFileSync(new URL('../agents/SKILL.md', import.meta.url), 'utf8');
  if (skill !== undefined && skill.replaceAll('\r\n', '\n') !== guide.replaceAll('\r\n', '\n')) left.push(`${SKILL}, for coding agents, is not that of ${to}. If you did not change it yourself, delete it and run \`npx inertia-rsc init\`.`);
  for (const [file, text] of writes) writeFileSync(join(root, file), text);
  return { changed: [...writes.keys()], left, from, byHand: changesBetween(from, to) };
}

/** After the first version, up to the second. */
export const changesBetween = (from: string, to: string) =>
  CHANGES.filter(({ version }) => compare(version, from) > 0 && compare(version, to) <= 0).map(({ version, change }) => `${version}: ${change}`);

/** Those of the files that git would show as changed. None without git. */
function uncommitted(root: string, files: string[]): string[] {
  return files.filter((file) => {
    const { status, stdout } = spawnSync('git', ['status', '--porcelain', '--', file], { cwd: root, encoding: 'utf8' });
    return status === 0 && stdout.trim() !== '';
  });
}

/** The Cargo.toml of the workspace that the app is in. */
function above(root: string): string | undefined {
  for (let folder = root; ; folder = dirname(folder)) {
    const file = join(folder, 'Cargo.toml');
    if (existsSync(file) && /^\[workspace\.dependencies/m.test(readFileSync(file, 'utf8'))) return file;
    if (folder === dirname(folder)) return undefined;
  }
}
