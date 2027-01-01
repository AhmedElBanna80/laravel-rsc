#!/usr/bin/env node
// inertia-rsc init            add the library to the app in this folder
// inertia-rsc make page Venue   markup, handler, client page and route
// inertia-rsc doctor          is everything in this app as the library needs it?
// inertia-rsc upgrade         bring the app to the version of this package
// inertia-rsc lsp             a language server for .rsx files, which an editor starts
// inertia-rsc fmt             format the .rsx files, or those that are named
// inertia-rsc fmt --check     only name those that are not formatted, for CI
// inertia-rsc props           write client-props.json
// inertia-rsc props --check   only fail when it is out of date, for CI

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { examine, examinePage, type Own } from '../doctor.js';
import { filesIn } from '../editor.js';
import { format, FormatError, optionsFor } from '../format.js';
import { init, type Outcome } from '../init.js';
import { serve } from '../lsp.js';
import { makePage } from '../make.js';
import { upgrade } from '../upgrade.js';
import { describe, isWritten, write } from './reader.js';

const USAGE = 'Usage: inertia-rsc init [--no-install]\n       inertia-rsc make page Venue [--path /venue]\n       inertia-rsc doctor [--url http://localhost:8000/a-page]\n       inertia-rsc upgrade [--no-install]\n       inertia-rsc lsp\n       inertia-rsc fmt [--check] [files or folders]\n       inertia-rsc props [--check] [--client-dir resources/js/components]';

const { values, positionals } = read(() => parseArgs({
  allowPositionals: true,
  options: { help: { type: 'boolean', short: 'h' }, check: { type: 'boolean' }, 'no-install': { type: 'boolean' }, url: { type: 'string' }, path: { type: 'string' }, 'client-dir': { type: 'string', default: 'resources/js/components' } },
}));
if (values.help || positionals.join() === 'help') {
  console.log(USAGE);
  process.exit();
}
if (positionals.join() === 'init') {
  setUp();
  process.exit();
}
if (positionals.join() === 'upgrade') {
  bringUp();
  process.exit();
}
if (positionals[0] === 'make' && positionals[1] === 'page' && positionals.length === 3) {
  make(positionals[2]!);
  process.exit();
}
if (positionals[0] === 'fmt') process.exit(formatFiles(positionals.slice(1)));
if (positionals.join() === 'doctor') process.exit(await examineApp());
if (positionals.join() === 'lsp') serve();
else writeProps();

function read<T>(parse: () => T): T {
  try {
    return parse();
  } catch (error) {
    return fail(`${(error as Error).message}\n${USAGE}`);
  }
}

function writeProps(): void {
  if (positionals.join() !== 'props') fail(USAGE);
  const folder = resolve(values['client-dir']);
  if (!existsSync(folder)) fail(`${folder} does not exist.\n${USAGE}`);

  const description = describe(process.cwd(), folder);
  const file = relative(process.cwd(), description.file);
  if (values.check) {
    if (!isWritten(description)) fail(`${file} is out of date. Run \`npx inertia-rsc props\` and commit it.`);
  } else {
    write(description);
  }
  if (description.errors.length > 0) fail(`${description.errors.join('\n')}\nThe props of these client components are not checked until this is fixed.`);
  console.log(`${file} is up to date.`);
}

function formatFiles(names: string[]): number {
  const missing = names.find((name) => !existsSync(name));
  if (missing !== undefined) fail(`${missing} does not exist.`);
  if (names.length === 0 && !existsSync('resources/rsx')) fail(`resources/rsx does not exist.\n${USAGE}`);
  const files = (names.length > 0 ? names : ['resources/rsx']).flatMap((name) => (statSync(name).isDirectory() ? filesIn(name, /\.rsx$/).sort() : [name]));
  let [changed, wrong] = [0, 0];
  for (const file of files) {
    const text = readFileSync(file, 'utf8');
    try {
      const formatted = format(text, optionsFor(dirname(resolve(file))));
      if (formatted === text) continue;
      changed++;
      if (values.check) console.log(`${file} is not formatted.`);
      else writeFileSync(file, formatted);
    } catch (error) {
      if (!(error instanceof FormatError)) throw error;
      wrong++;
      console.error(`${file}:${/^\d/.test(error.message) ? '' : ' '}${error.message}`);
    }
  }
  if (!values.check) console.log(`${changed} of ${files.length} files changed.`);
  return wrong > 0 || (values.check && changed > 0) ? 1 : 0;
}

/** This package. */
function ownPackage(): Own {
  return JSON.parse(readFileSync(new URL('../../../package.json', import.meta.url), 'utf8')) as Own;
}

async function examineApp(): Promise<number> {
  const findings = examine(process.cwd(), ownPackage());
  if (values.url !== undefined) {
    try {
      const answer = await fetch(values.url, { headers: { accept: 'text/html' }, signal: AbortSignal.timeout(20_000) });
      findings.push(...examinePage(values.url, answer.status, await answer.text()));
    } catch (error) {
      findings.push({ state: 'wrong', text: `${values.url} does not answer: ${(error as Error).message}.`, fix: 'Start the app first.' });
    }
  }
  const signs = { fine: 'ok   ', note: 'note ', wrong: 'WRONG' };
  for (const { state, text, fix } of findings) console.log(`${signs[state]}  ${text}${fix ? `\n       -> ${fix}` : ''}`);
  const count = findings.filter(({ state }) => state === 'wrong').length;
  console.log(count > 0 ? `\n${count} to repair.` : '\nNothing is wrong.');
  return count > 0 ? 1 : 0;
}

function setUp(): void {
  const own = ownPackage();
  let outcome;
  try {
    outcome = init(process.cwd(), own.version);
  } catch (error) {
    fail((error as Error).message);
  }
  // React's decoder must be of the very version of React.
  const packages = ['react', 'react-dom', 'react-server-dom-webpack'].map((name) => `${name}@${own.peerDependencies[name]}`);
  const add = { npm: ['install', '--save-exact'], pnpm: ['add', '--save-exact'], yarn: ['add', '--exact'], bun: ['add', '--exact'] }[manager()];
  install([...add, ...packages], outcome);

  report(outcome);
  console.log('\nNext: `npx inertia-rsc make page Venue`, and then your `dev` script.');
}

function bringUp(): void {
  const own = ownPackage();
  let outcome;
  try {
    outcome = upgrade(process.cwd(), own);
  } catch (error) {
    fail((error as Error).message);
  }
  if (outcome.changed.length === 0 && outcome.left.length === 0) {
    console.log(`The app is at ${own.version}, the version of this command. For the newest one: npx inertia-rsc@latest upgrade`);
    return;
  }
  // It brings the lock file up to date too.
  if (outcome.changed.includes('package.json')) install(['install'], outcome);
  report(outcome);
  if (outcome.byHand.length > 0) console.log(`\nTo change by hand, from ${outcome.from} to ${own.version}, where your app has it:\n${outcome.byHand.map((step) => `  - ${step}`).join('\n')}`);
  console.log('\nNext: `npx inertia-rsc props`, `cargo build`, which brings Cargo.lock up to date, and `npx inertia-rsc doctor`.');
}

type Manager = 'npm' | 'pnpm' | 'yarn' | 'bun';

/** What the app installs its packages with. */
function manager(): Manager {
  const locks: [string, Manager][] = [['pnpm-lock.yaml', 'pnpm'], ['yarn.lock', 'yarn'], ['bun.lock', 'bun'], ['bun.lockb', 'bun'], ['package-lock.json', 'npm']];
  // In a workspace it is in a folder above, but not outside of the repository.
  const folders = [process.cwd()];
  while (!existsSync(join(folders.at(-1)!, '.git')) && folders.at(-1) !== dirname(folders.at(-1)!)) folders.push(dirname(folders.at(-1)!));
  const inside = existsSync(join(folders.at(-1)!, '.git')) ? folders : folders.slice(0, 1);
  return inside.flatMap((folder) => locks.filter(([lock]) => existsSync(join(folder, lock))))[0]?.[1] ?? 'npm';
}

function install(args: string[], outcome: Outcome): void {
  const command = [manager(), ...args].join(' ');
  if (values['no-install']) outcome.left.unshift(`install the packages: ${command}`);
  else if (spawnSync(manager(), args, { stdio: 'inherit', shell: process.platform === 'win32' }).status !== 0) outcome.left.unshift(`the packages could not be installed. Run: ${command}`);
}

function make(name: string): void {
  try {
    const outcome = makePage(process.cwd(), name, values.path);
    report(outcome);
    console.log(`\nThe page is at ${outcome.address}. Its markup is in ${outcome.changed[0]}.`);
  } catch (error) {
    fail((error as Error).message);
  }
}

function report({ changed, left }: Outcome): void {
  console.log(changed.length > 0 ? `\nChanged:\n${changed.map((file) => `  ${file}`).join('\n')}` : '\nNothing had to be changed.');
  if (left.length > 0) console.log(`\nLeft to you:\n${left.map((step) => `  - ${step}`).join('\n')}`);
}

function fail(message: string): never {
  console.error(message);
  process.exit(1);
}
