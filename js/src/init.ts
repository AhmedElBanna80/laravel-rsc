// `npx inertia-rsc init`: adds the library to an Inertia app of Laravel Rust.
//
// Each edit is a function from the text of a file to its new text. It gives `undefined` when it
// does not recognize what is there; the step is then left to the developer, with what to write.
// Nothing is overwritten, and a second run changes nothing.

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';

import { allFiles, componentName } from './props/reader.js';

export const CLIENT_DIR = 'resources/js/components';
/** When files in the folder above are not client components. */
const OTHER_CLIENT_DIR = 'resources/js/client';
const SERVE = 'cargo run -- serve';
/** The version of `laravel-rust` in the Cargo.toml of this repository. */
export const LARAVEL = '0.7';

type Edit = (text: string) => string | undefined;

/** Where the bracket at `open` closes. Brackets in texts and comments do not count. */
export function closing(text: string, open: number): number {
  let depth = 0;
  for (let at = open; at < text.length; at++) {
    const rest = text.slice(at, at + 4);
    if (rest.startsWith('//')) {
      at = text.indexOf('\n', at);
      if (at < 0) return -1;
    } else if (rest.startsWith('/*')) {
      at = text.indexOf('*/', at) + 1;
      if (at < 1) return -1;
    } else if (/["'`]/.test(text[at]!)) {
      // `'a` in Rust is a lifetime, not the start of a text.
      const quoted = /^(?:"(?:\\[^]|[^"\\])*"|'(?:\\[^]|[^'\\\n])*'|`(?:\\[^]|[^`\\])*`)/.exec(text.slice(at));
      if (quoted) at += quoted[0].length - 1;
    } else if ('([{'.includes(text[at]!)) {
      depth++;
    } else if (')]}'.includes(text[at]!) && --depth === 0) {
      return at;
    }
  }
  return -1;
}

const indentAt = (text: string, at: number) => /^[ \t]*/.exec(text.slice(text.lastIndexOf('\n', at - 1) + 1))![0];

/** After the last `import`, or at the start. */
function addImport(text: string, line: string): string {
  const imports = [...text.matchAll(/^import\s[^;]*?['"][^'"\n]+['"];?[ \t]*$/gm)];
  const last = imports.at(-1);
  const at = last ? last.index + last[0].length : 0;
  return last ? `${text.slice(0, at)}\n${line}${text.slice(at)}` : `${line}\n${text}`;
}

export const cargoToml =
  (version: string): Edit =>
  (text) => {
    if (!/^\[dependencies\][ \t]*$/m.test(text)) return undefined;
    const add = (toml: string, table: string, name: string) => {
      // Only in this table: the name can be in another one as well, such as `[patch.crates-io]`.
      const lines = new RegExp(`^\\[${table}\\][ \\t]*\\n(?:(?!\\[).*\\n?)*`, 'm').exec(toml)?.[0] ?? '';
      if (new RegExp(`^${name}\\s*=`, 'm').test(lines) || toml.includes(`[${table}.${name}]`)) return toml;
      const line = `${name} = "=${version}"`;
      const header = new RegExp(`^\\[${table}\\][ \\t]*$`, 'm');
      if (header.test(toml)) return toml.replace(header, (found) => `${found}\n${line}`);
      // After the dependencies, before what follows them and its comment.
      const start = toml.search(/^\[dependencies\][ \t]*$/m);
      const next = /\n(?:[ \t]*(?:#.*)?\n)*(?=\[)/.exec(toml.slice(start + 1));
      const at = next ? start + 1 + next.index : toml.trimEnd().length;
      return `${toml.slice(0, at)}\n\n[${table}]\n${line}${toml.slice(at) || '\n'}`;
    };
    return add(add(text, 'dependencies', 'inertia-rsc'), 'build-dependencies', 'inertia-rsc-build');
  };

export const compilerCall = (clientDir: string) =>
  `inertia_rsc_build::Compiler::new("resources/rsx")${clientDir === CLIENT_DIR ? '' : `.client_dir("${clientDir}")`}.run_or_exit();`;

export const buildRs =
  (clientDir: string): Edit =>
  (text) => {
    if (text.includes('inertia_rsc_build')) return text;
    if (text.trim() === '') return `fn main() {\n    ${compilerCall(clientDir)}\n}\n`;
    const main = /^fn main\(\)[^{]*\{/m.exec(text);
    if (!main) return undefined;
    const at = main.index + main[0].length;
    return `${text.slice(0, at)}\n    ${compilerCall(clientDir)}${text.slice(at)}`;
  };

/** `inertia::middleware(H)` in the `web` group becomes `install!`, after the app's own middleware. */
export const middleware: Edit = (text) => {
  if (text.includes('inertia_rsc::install!')) return text;
  const start = /\.with_middleware\(\s*(?:move\s*)?\|\s*(\w+)\s*,\s*\w+\s*\|\s*\{/.exec(text);
  if (!start) return undefined;
  const open = start.index + start[0].length - 1;
  const end = closing(text, open);
  let body = text.slice(open + 1, end);

  const append = /\s*\.append\(\s*(?:laravel::)?inertia::middleware\(/.exec(body);
  if (end < 0 || !append || body.indexOf('inertia::middleware(') !== body.lastIndexOf('inertia::middleware(')) return undefined;
  const argument = append.index + append[0].length - 1;
  const handler = body.slice(argument + 1, closing(body, argument)).trim();
  const after = closing(body, append.index + append[0].indexOf('(')) + 1;
  body = body.slice(0, append.index) + body.slice(after).replace(/^\s*(?=\.)/, '');
  // Nothing else was in the group.
  const name = start[1]!;
  body = body.replace(new RegExp(`\\n[ \\t]*${name}\\.web\\(\\s*\\|\\s*(\\w+)\\s*\\|\\s*(?:\\{\\s*\\1;?\\s*\\}|\\1)\\s*\\);`), '');

  const indent = indentAt(text, start.index);
  const install = `${indent}    inertia_rsc::install!(${name}, inertia = ${handler});`;
  const result = `${text.slice(0, open + 1)}${body.trimEnd()}\n${install}\n${indent}${text.slice(end)}`;
  return withoutUnusedImport(result);
};

/** `use laravel::{Application, inertia, model};`, when nothing says `inertia::` any more. */
function withoutUnusedImport(text: string): string {
  if (/(?<![\w:])inertia::(?!\{|\*)/.test(text.replace(/^use .*$/gm, ''))) return text;
  return text
    .replace(/^use laravel::inertia;\n/m, '')
    .replace(/^use laravel::\{([^{}]*)\};/m, (all, list: string) => {
      const names = list.split(',').map((name) => name.trim()).filter(Boolean);
      const kept = names.filter((name) => name !== 'inertia');
      if (kept.length === names.length) return all;
      return kept.length === 1 ? `use laravel::${kept[0]};` : `use laravel::{${kept.join(', ')}};`;
    });
}

export const pluginCall = (clientDir: string) =>
  `inertiaRsc({ ${clientDir === CLIENT_DIR ? '' : `clientDir: '${clientDir}', `}serve: '${SERVE}' })`;

export const viteConfig =
  (clientDir: string): Edit =>
  (text) => {
    if (text.includes('inertia-rsc/vite')) return text;
    const name = /import\s+(\w+)\s+from\s+['"]@inertiajs\/vite['"]/.exec(text)?.[1];
    const call = name && new RegExp(`(?<![\\w.])${name}\\(`).exec(text);
    if (!call) return undefined;
    const end = closing(text, call.index + call[0].length - 1);
    if (end < 0) return undefined;
    const line = text.slice(text.lastIndexOf('\n', call.index) + 1, call.index);
    const between = line.trim() === '' ? `,\n${line}` : ', ';
    let result = `${text.slice(0, end + 1)}${between}${pluginCall(clientDir)}${text.slice(end + 1)}`;
    // Files that are written by the library, for the formatter of Vite Plus.
    result = result.replace(/(\bfmt:\s*\{[^{}]*?ignorePatterns:\s*\[)([^\]]*?)(,?\s*)\]/, (_, before: string, list: string, tail: string) => {
      const mine = generated(clientDir).map((path) => `'${path}'`).join(', ');
      return `${before}${list}${list.trim() === '' ? '' : ', '}${mine}${tail.replace(',', '')}]`;
    });
    return addImport(result, "import inertiaRsc from 'inertia-rsc/vite';");
  };

const generated = (clientDir: string) => [`${dirname(clientDir)}/client-props.json`, `${dirname(clientDir)}/server/**`];

/** The options of `createInertiaApp`, by name, and where they are. */
function appOptions(text: string): { open: number; names: string[] } | undefined {
  const call = /createInertiaApp(?:<[^(]*>)?\(\s*\{/.exec(text);
  if (!call) return undefined;
  const open = call.index + call[0].length - 1;
  const end = closing(text, open);
  if (end < 0) return undefined;
  const names: string[] = [];
  for (let at = open + 1; at < end; at++) {
    const key = /^\s*(?:async\s+)?(\w+)\s*(?=[:,(}])/.exec(text.slice(at, end + 1));
    if (key) names.push(key[1]!);
    // To the comma after this option.
    for (; at < end && text[at] !== ','; at++) if ('([{'.includes(text[at]!)) at = Math.max(at, closing(text, at));
  }
  return { open, names };
}

export const appTsx: Edit = (text) => {
  if (text.includes('mountWithServerContent')) return text;
  const empty = text.replace(/createInertiaApp\(\s*\)/, 'createInertiaApp({\n  setup: mountWithServerContent,\n})');
  if (empty !== text) return addImport(empty, "import { mountWithServerContent } from 'inertia-rsc';");
  const options = appOptions(text);
  if (!options || options.names.includes('setup')) return undefined;
  const indent = /^\n?([ \t]*)/.exec(text.slice(options.open + 1))![1] || '  ';
  const added = `${text.slice(0, options.open + 1)}\n${indent}setup: mountWithServerContent,${text.slice(options.open + 1)}`;
  return addImport(added, "import { mountWithServerContent } from 'inertia-rsc';");
};

/** Options that say nothing about what a page looks like in Node. */
const BROWSER_ONLY = ['setup', 'progress', 'resolve', 'pages', 'serverHead', 'defaults', 'id'];

/** `ssr.tsx`, and the options of `app.tsx` that it may need too. */
export function ssrTsx(app: string, extension = 'tsx'): { text: string; missing: string[] } {
  const names = appOptions(app)?.names ?? [];
  const typed = extension === 'tsx';
  const tab = /^([ \t]+)\S/m.exec(app)?.[1] ?? '  '; // As the app has it.
  const pages = `import.meta.glob${typed ? '<ResolvedComponent>' : ''}('./pages/**/*.${extension}', { eager: true })`;
  return {
    missing: names.filter((name) => !BROWSER_ONLY.includes(name)),
    text: `// Inertia's Node process. It turns a page into HTML for a first visit; the server
// components inside were already rendered by Rust.
${typed ? "import type { ResolvedComponent } from '@inertiajs/react';\n" : ''}import createServer from '@inertiajs/react/server';
import { renderPages } from 'inertia-rsc/server';

const pages = ${pages};

createServer(
${tab}renderPages({${names.includes('serverHead') ? `\n${tab}${tab}serverHead: true,` : ''}
${tab}${tab}resolve: (name) => pages[\`./pages/\${name}.${extension}\`]${typed ? '!' : ''},
${tab}}),
${tab}{ host: '127.0.0.1' }, // Only for the Rust app on this machine.
);
`,
  };
}

export const env: Edit = (text) => {
  if (/^INERTIA_SSR=.*$/m.test(text)) return text.replace(/^INERTIA_SSR=.*$/m, 'INERTIA_SSR=true');
  return `${text}${text === '' || text.endsWith('\n') ? '' : '\n'}INERTIA_SSR=true\n`;
};

/** Vite starts the Rust app now, so the `dev` script must not do it as well. */
export const devScript: Edit = (command) => {
  const commands = [...command.matchAll(/"([^"]*)"/g)];
  const at = commands.findIndex(([, run]) => run === 'npm run dev:server');
  if (at < 0) return /cargo run|dev:server/.test(command) ? undefined : command;
  const without = (flag: RegExp, text: string) =>
    text.replace(flag, (all, name: string, list: string) => {
      const items = list.split(',');
      return items.length === commands.length ? `${name}${items.filter((_, index) => index !== at).join(',')}` : all;
    });
  return without(/(--prefix-colors |-c )(\S+)/, without(/(--names |-n )(\S+)/, command.replace(/\s*"npm run dev:server"/, '')));
};

const SKILLS = '.agents/skills';
export const SKILL = `${SKILLS}/server-components/SKILL.md`;
const SKILL_LINE = '- `server-components` — Pages with React server components in Rust (`.rsx` files), server actions, client components, and caching with `inertia-rsc`.';

/** A line in the list of skills of Laravel's `AGENTS.md`. */
export const agentsMd: Edit = (text) => {
  if (text.includes('`server-components`')) return text;
  const listed = [...text.matchAll(/^- `[\w-]+`.*$/gm)].filter(({ index }) => /^#+ Skills[ \t]*$/m.exec(text.slice(text.lastIndexOf('\n#', index) + 1, index)));
  const last = listed.at(-1);
  if (!last) return undefined;
  const end = last.index + last[0].length;
  return `${text.slice(0, end)}\n${SKILL_LINE}${text.slice(end)}`;
};

export function rustFiles(folder: string): string[] {
  if (!existsSync(folder)) return [];
  return readdirSync(folder, { recursive: true, withFileTypes: true }).filter((file) => file.isFile() && file.name.endsWith('.rs')).map((file) => join(file.parentPath, file.name));
}

/** The version that Cargo.toml asks for. */
export const laravelOf = (cargo: string) => /^laravel-rust\s*=\s*(?:"|\{[^}\n]*?\bversion\s*=\s*")[\^~=\s]*([\d.]+)/m.exec(cargo)?.[1];

export type Outcome = { changed: string[]; left: string[] };

/** Changes the app in `root`. Throws, before it changes anything, when this is no app for it. */
export function init(root: string, version: string): Outcome {
  const path = (file: string) => join(root, file);
  const read = (file: string) => (existsSync(path(file)) ? readFileSync(path(file), 'utf8') : undefined);
  const cargo = read('Cargo.toml');
  if (cargo === undefined || !/^laravel-rust\b/m.test(cargo)) throw new Error('This folder has no Cargo.toml with laravel-rust. Run this in the folder of a Laravel Rust app.');
  const laravel = laravelOf(cargo);
  if (laravel !== undefined && laravel !== LARAVEL && !laravel.startsWith(`${LARAVEL}.`)) {
    throw new Error(`inertia-rsc ${version} needs laravel-rust ${LARAVEL}, and Cargo.toml asks for ${laravel}. Upgrade the app first: https://laravel.com/rust/docs/upgrade`);
  }
  if (!read('package.json')?.includes('"@inertiajs/react"')) throw new Error('package.json has no @inertiajs/react. inertia-rsc adds to an Inertia app with React.');
  const app = ['resources/js/app.tsx', 'resources/js/app.jsx'].find((file) => existsSync(path(file)));
  if (app === undefined) throw new Error('There is no resources/js/app.tsx or app.jsx.');

  const writes = new Map<string, string>();
  const left: string[] = [];
  const edit = (file: string, change: Edit, otherwise: string) => {
    const before = read(file) ?? '';
    const after = change(before);
    if (after === undefined) left.push(`${file}: ${otherwise}`);
    else if (after !== before) writes.set(file, after);
  };

  const clientDir = clientFolder(root);
  edit('Cargo.toml', cargoToml(version), `add inertia-rsc = "=${version}" to the dependencies, and inertia-rsc-build to the build-dependencies.`);
  edit('build.rs', buildRs(clientDir), `call this in \`main\`: ${compilerCall(clientDir)}`);

  const sources = rustFiles(path('src')).map((file) => relative(root, file).replaceAll('\\', '/'));
  if (!sources.some((file) => read(file)!.includes('inertia_rsc::install!'))) {
    const file = sources.find((source) => /\binertia::middleware\(/.test(read(source)!));
    const otherwise = 'in `with_middleware`, put `inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);` in place of `inertia::middleware(HandleInertiaRequests)`, after your own middleware.';
    if (file) edit(file, middleware, otherwise);
    else left.push(`src: ${otherwise}`);
  }

  const config = ['vite.config.ts', 'vite.config.js', 'vite.config.mts', 'vite.config.mjs'].find((file) => existsSync(path(file))) ?? 'vite.config.ts';
  edit(config, viteConfig(clientDir), `add ${pluginCall(clientDir)} to the plugins, from 'inertia-rsc/vite'.`);
  edit(app, appTsx, 'give createInertiaApp `setup: mountWithServerContent`, from \'inertia-rsc\'. What your own `setup` puts around the app can go in another `App`: `mountWithServerContent({ ...options, App: Mine })`.');

  const extension = app.slice(-3);
  const ssr = `resources/js/ssr.${extension}`;
  const made = ssrTsx(read(app)!, extension);
  const existing = read(ssr);
  if (existing === undefined) {
    writes.set(ssr, made.text);
    if (made.missing.length > 0) left.push(`${ssr}: ${app} gives createInertiaApp ${made.missing.map((name) => `\`${name}\``).join(', ')}. Give renderPages the same, if it changes the HTML of a page.`);
  } else if (!existing.includes('inertia-rsc/server')) {
    left.push(`${ssr}: give createServer the result of \`renderPages({ resolve })\`, from 'inertia-rsc/server'.`);
  }

  for (const file of ['.env', '.env.example']) if (existsSync(path(file))) edit(file, env, 'set INERTIA_SSR=true.');
  const dev = (JSON.parse(read('package.json')!) as { scripts?: { dev?: string } }).scripts?.dev;
  if (dev !== undefined) {
    const command = devScript(dev);
    if (command === undefined) left.push(`package.json: Vite starts the Rust app from now on (\`serve\` in ${config}). Take it out of the script \`dev\`.`);
    else if (command !== dev) edit('package.json', (text) => text.replace(JSON.stringify(dev), () => JSON.stringify(command)), '');
  }
  const ignore = '.prettierignore';
  if (existsSync(path(ignore))) {
    edit(ignore, (text) => generated(clientDir).reduce((all, line) => (all.includes(line) ? all : `${all.trimEnd()}\n${line}\n`), text), '');
  }

  // A guide for coding agents, where an app has such guides.
  if (existsSync(path(SKILLS))) {
    if (!existsSync(path(SKILL))) writes.set(SKILL, readFileSync(new URL('../agents/SKILL.md', import.meta.url), 'utf8'));
    if (existsSync(path('AGENTS.md'))) edit('AGENTS.md', agentsMd, `tell coding agents about ${SKILL}: ${SKILL_LINE.slice(2)}`);
  }

  for (const [file, text] of writes) {
    mkdirSync(dirname(path(file)), { recursive: true });
    writeFileSync(path(file), text);
  }
  for (const folder of ['resources/rsx', clientDir]) mkdirSync(path(folder), { recursive: true });
  return { changed: [...writes.keys()], left };
}

/** Every file with a capital letter in the client folder must have a default export. */
export function clientFolder(root: string): string {
  const folder = join(root, CLIENT_DIR);
  if (!existsSync(folder)) return CLIENT_DIR;
  const files = allFiles(folder);
  const names = new Set(files.map(componentName));
  const fits = files.every((file) => /\bexport\s+default\b|\bas\s+default\b/.test(readFileSync(join(folder, file), 'utf8')));
  return fits && names.size === files.length ? CLIENT_DIR : OTHER_CLIENT_DIR;
}
