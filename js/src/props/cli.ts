#!/usr/bin/env node
// inertia-rsc init            add the library to the app in this folder
// inertia-rsc props           write client-props.json
// inertia-rsc props --check   only fail when it is out of date, for CI

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { relative, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { init } from '../init.js';
import { describe, isWritten, write } from './reader.js';

const USAGE = 'Usage: inertia-rsc init [--no-install]\n       inertia-rsc props [--check] [--client-dir resources/js/components]';

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { check: { type: 'boolean' }, 'no-install': { type: 'boolean' }, 'client-dir': { type: 'string', default: 'resources/js/components' } },
});
if (positionals.join() === 'init') {
  setUp();
  process.exit();
}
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

function setUp(): void {
  const own = JSON.parse(readFileSync(new URL('../../../package.json', import.meta.url), 'utf8')) as { version: string; peerDependencies: Record<string, string> };
  let outcome;
  try {
    outcome = init(process.cwd(), own.version);
  } catch (error) {
    fail((error as Error).message);
  }
  // React's decoder must be of the very version of React.
  const packages = ['react', 'react-dom', 'react-server-dom-webpack'].map((name) => `${name}@${own.peerDependencies[name]}`);
  const managers: [string, string[]][] = [
    ['pnpm-lock.yaml', ['pnpm', 'add', '--save-exact']],
    ['yarn.lock', ['yarn', 'add', '--exact']],
    ['bun.lock', ['bun', 'add', '--exact']],
  ];
  const [name, ...args] = [...(managers.find(([lock]) => existsSync(lock))?.[1] ?? ['npm', 'install', '--save-exact']), ...packages];
  if (values['no-install']) outcome.left.unshift(`install the packages: ${[name, ...args].join(' ')}`);
  else if (spawnSync(name!, args, { stdio: 'inherit', shell: process.platform === 'win32' }).status !== 0) {
    outcome.left.unshift(`the packages could not be installed. Run: ${[name, ...args].join(' ')}`);
  }

  console.log(outcome.changed.length > 0 ? `\nChanged:\n${outcome.changed.map((file) => `  ${file}`).join('\n')}` : '\nNothing had to be changed.');
  if (outcome.left.length > 0) console.log(`\nLeft to you:\n${outcome.left.map((step) => `  - ${step}`).join('\n')}`);
  console.log('\nNext: write a page, as in step 2 of "Set up" in the README. Then run your `dev` script.');
}

function fail(message: string): never {
  console.error(message);
  process.exit(1);
}
