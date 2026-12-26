#!/usr/bin/env node
// inertia-rsc props           write client-props.json
// inertia-rsc props --check   only fail when it is out of date, for CI

import { existsSync } from 'node:fs';
import { relative, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { describe, isWritten, write } from './reader.js';

const USAGE = 'Usage: inertia-rsc props [--check] [--client-dir resources/js/components]';

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { check: { type: 'boolean' }, 'client-dir': { type: 'string', default: 'resources/js/components' } },
});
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

function fail(message: string): never {
  console.error(message);
  process.exit(1);
}
