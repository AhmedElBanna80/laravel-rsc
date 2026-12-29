// `npx inertia-rsc doctor`: is everything in this app as the library needs it? It only reads.
// Most of what it finds has no error message of its own: the page works, but slower or without HTML.

import { existsSync, readFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';

import { CLIENT_DIR, LARAVEL, rustFiles } from './init.js';
import { describe, isWritten } from './props/reader.js';

/** `wrong` does not work, `note` works, and may not be what you want. */
export type Finding = { state: 'fine' | 'note' | 'wrong'; text: string; fix?: string };
export type Own = { version: string; peerDependencies: Record<string, string> };

/** The versions of a crate in Cargo.lock. */
export function locked(lock: string, name: string): string[] {
  return [...lock.matchAll(/\[\[package\]\]\r?\nname = "([^"]+)"\r?\nversion = "([^"]+)"/g)].filter((found) => found[1] === name).map((found) => found[2]!);
}

/** The value that Laravel uses: the first one, without quotes and a comment. */
export function setting(env: string, name: string): { value: string | undefined; times: number } {
  const lines = [...env.matchAll(new RegExp(`^[ \\t]*(?:export[ \\t]+)?${name}[ \\t]*=[ \\t]*(.*)$`, 'gm'))];
  const value = lines[0]?.[1]!.replace(/\s+#.*$/, '').trim().replace(/^(["'])(.*)\1$/, '$2');
  return { value, times: lines.length };
}

// `'**/*.md'` is no comment.
const withoutComments = (text: string) =>
  text.replace(/"(?:\\[^]|[^"\\])*"|'(?:\\.|[^'\\\n])*'|`(?:\\[^]|[^`\\])*`|\/\*[^]*?\*\/|\/\/.*$/gm, (found) => (found.startsWith('/') ? '' : found));

export function examine(root: string, own: Own): Finding[] {
  const findings: Finding[] = [];
  const fine = (text: string) => void findings.push({ state: 'fine', text });
  const note = (text: string, fix: string) => void findings.push({ state: 'note', text, fix });
  const wrong = (text: string, fix: string) => void findings.push({ state: 'wrong', text, fix });
  const read = (file: string) => (existsSync(join(root, file)) ? readFileSync(join(root, file), 'utf8') : undefined);
  const code = (file: string) => withoutComments(read(file) ?? '');
  const first = (...files: string[]) => files.find((file) => existsSync(join(root, file)));

  // Versions.
  const lock = above(root, 'Cargo.lock');
  if (lock === undefined) note('There is no Cargo.lock yet, so the versions of the crates are not known.', 'Run `cargo build`, and then this again.');
  else {
    const other = ['inertia-rsc', 'inertia-rsc-build'].flatMap((name) => {
      const versions = locked(lock, name);
      return versions.length === 1 && versions[0] === own.version ? [] : [`${name} ${versions.join(' and ') || '(missing)'}`];
    });
    if (other.length > 0) wrong(`The npm package is ${own.version}, but Cargo.lock has ${other.join(', ')}.`, `Use =${own.version} for both crates in Cargo.toml, or install the npm package of their version.`);
    else fine(`The crates and the npm package are ${own.version}.`);
    const laravel = locked(lock, 'laravel-rust');
    if (laravel.length !== 1 || !laravel[0]!.startsWith(`${LARAVEL}.`)) wrong(`This version needs laravel-rust ${LARAVEL}, and Cargo.lock has ${laravel.join(' and ') || 'none'}.`, 'https://laravel.com/rust/docs/upgrade');
    else fine(`laravel-rust is ${laravel[0]}.`);
  }
  const react = ['react', 'react-dom', 'react-server-dom-webpack'].map((name) => {
    const text = above(root, `node_modules/${name}/package.json`);
    return { name, installed: text && (JSON.parse(text) as { version: string }).version, needed: own.peerDependencies[name]! };
  });
  const unlike = react.filter(({ installed, needed }) => installed !== needed);
  if (unlike.length > 0) {
    wrong(`React must be of exactly one version: ${unlike.map(({ name, installed, needed }) => `${name} is ${installed ?? 'not installed'}, not ${needed}`).join('; ')}.`, `npm install --save-exact ${react.map(({ name, needed }) => `${name}@${needed}`).join(' ')}`);
  } else fine(`React and its decoder are ${react[0]!.installed}.`);

  // What `init` writes.
  const build = code('build.rs');
  if (!/inertia_rsc_build\b/.test(build) || !build.includes('run_or_exit')) wrong('build.rs does not compile the .rsx files.', 'inertia_rsc_build::Compiler::new("resources/rsx").run_or_exit();');
  else fine('build.rs compiles the .rsx files.');

  const sources = rustFiles(join(root, 'src')).map((path) => {
    const file = relative(root, path).replaceAll('\\', '/');
    return { file, text: code(file) };
  });
  const twice = sources.find(({ text }) => /\binstall!\([^;]*\binertia\s*=/.test(text) && /(?<!inertia_rsc::)\binertia::middleware\(/.test(text));
  if (!sources.some(({ text }) => /\binertia_rsc::install!|\binstall!\(/.test(text))) wrong('The middleware is not installed, so server content and actions do not work.', 'inertia_rsc::install!(middleware, inertia = HandleInertiaRequests); in `with_middleware`');
  else if (twice) wrong(`${twice.file} adds \`inertia::middleware\`, which \`install!\` does already.`, 'Remove it, and give the handler to `install!`: inertia = HandleInertiaRequests.');
  else fine('The middleware is installed.');

  const config = first('vite.config.ts', 'vite.config.js', 'vite.config.mts', 'vite.config.mjs');
  const vite = config ? code(config) : '';
  if (!vite.includes('inertia-rsc/vite')) wrong('The Vite plugin is missing.', "inertiaRsc() in the plugins, from 'inertia-rsc/vite'");
  else fine('The Vite plugin is there.');
  const folders = { rust: /\.client_dir\(\s*"([^"]+)"/.exec(build)?.[1], vite: /\bclientDir:\s*['"]([^'"]+)['"]/.exec(vite)?.[1] };
  const clientDir = folders.vite ?? folders.rust ?? CLIENT_DIR;
  if (resolve(root, folders.rust ?? CLIENT_DIR) !== resolve(root, folders.vite ?? CLIENT_DIR)) wrong(`The folder of the client components is ${folders.rust ?? 'the usual one'} in build.rs, and ${folders.vite ?? 'the usual one'} in ${config}.`, 'Give both the same path.');

  const app = first('resources/js/app.tsx', 'resources/js/app.jsx');
  if (!app || !code(app).includes('mountWithServerContent')) wrong(`${app ?? 'resources/js/app.tsx'} does not start the app with \`mountWithServerContent\`.`, "setup: mountWithServerContent, from 'inertia-rsc'");
  else fine(`${app} starts the app with server content.`);

  // Client components.
  if (existsSync(resolve(root, clientDir))) {
    const description = describe(root, resolve(root, clientDir));
    const file = relative(root, description.file);
    if (description.errors.length > 0) wrong(`The props of some client components cannot be read:\n${description.errors.join('\n')}`, 'Repair these files.');
    else if (!isWritten(description)) wrong(`${file} is out of date, so Rust checks old props.`, `npx inertia-rsc props${resolve(root, clientDir) === resolve(root, CLIENT_DIR) ? '' : ` --client-dir ${clientDir}`}`);
    else fine('The props of the client components are up to date.');
  }

  // HTML of a first visit. Nothing says so when it is off.
  const ssr = first('resources/js/ssr.tsx', 'resources/js/ssr.jsx');
  if (!ssr || !code(ssr).includes('inertia-rsc/server')) wrong(`${ssr ?? 'resources/js/ssr.tsx'} does not use \`renderPages\`: pages with server content have no HTML at first.`, "createServer(renderPages({ resolve })), from 'inertia-rsc/server'");
  else fine(`${ssr} makes the HTML of pages.`);
  const env = read('.env');
  if (env !== undefined) {
    const { value, times } = setting(env, 'INERTIA_SSR');
    if (times > 1) note(`.env has INERTIA_SSR ${times} times. The first one counts: ${value}.`, 'Remove the others.');
    if (!/^(true|1)$/i.test(value ?? '')) note('INERTIA_SSR is not on in .env, so a first visit has no HTML until the scripts have run.', 'INERTIA_SSR=true');
    else fine('INERTIA_SSR is on.');
  }
  if (existsSync(join(root, 'public/build/manifest.json')) && !existsSync(join(root, 'bootstrap/ssr/app.js'))) {
    note('The scripts for the browser are built, and those for Node are not: in production there would be no HTML at first.', 'npm run build:ssr');
  }
  if (existsSync(join(root, 'public/hot'))) note('public/hot is there: Laravel takes its scripts from the dev server.', 'Remove the file, if Vite is not running.');
  return findings;
}

/** A file of the app, or of the workspace it is in. */
function above(root: string, file: string): string | undefined {
  for (let folder = resolve(root), up = ''; folder !== up; up = folder, folder = resolve(folder, '..')) {
    if (existsSync(join(folder, file))) return readFileSync(join(folder, file), 'utf8');
  }
  return undefined;
}

/** What a page of the running app is made of. */
export function examinePage(url: string, status: number, html: string): Finding[] {
  if (status >= 400) return [{ state: 'wrong', text: `${url} answered with status ${status}.`, fix: 'Give the address of a page with server content that needs no login.' }];
  const page = /<script[^>]*\bdata-page=[^>]*>/.exec(html);
  if (!page) return [{ state: 'wrong', text: `${url} is not an Inertia page.`, fix: 'Give the address of a page with server content.' }];
  const findings: Finding[] = [];
  if (!html.includes('"$rsc":')) findings.push({ state: 'note', text: `${url} has no server content.`, fix: 'Give the address of a page that uses `rsc.render`.' });
  if (/\bdata-server-rendered="true"/.test(html)) findings.push({ state: 'fine', text: `${url} arrives as HTML.` });
  else findings.push({ state: 'wrong', text: `${url} arrives without HTML: visitors wait for the scripts, and search engines may see nothing.`, fix: 'Set INERTIA_SSR=true and start the app again. In production Node must run: npm run build:ssr, and then npm run ssr.' });
  return findings;
}
