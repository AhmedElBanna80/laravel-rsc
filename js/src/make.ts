// `npx inertia-rsc make page Venue`: the markup, the handler and the client page, and the route.
// Overwrites nothing, and writes nothing at all when a file is already there.

import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { closing, rustFiles, type Outcome } from './init.js';

const HANDLERS = 'src/http/handlers';
const MODULES = `${HANDLERS}/mod.rs`;
const ROUTES = 'src/routes/web.rs';
/** Words of Rust that cannot name a module. */
const RESERVED = new Set(
  'abstract as async await become box break const continue crate do dyn else enum extern false final fn for gen if impl in let loop macro match mod move mut override priv pub ref return self static struct super trait true try type typeof unsafe unsized use virtual where while yield'.split(' '),
);

const words = (name: string, between: string) => name.replace(/(?<=[a-z\d])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])/g, between).toLowerCase();

/** `pub mod venue;`, in the order that rustfmt wants. */
export function addModule(text: string, module: string): string {
  const modules = [...text.matchAll(/^(?:pub(?:\([^)]*\))? )?mod (\w+);/gm)];
  if (modules.some(([, name]) => name === module)) return text;
  const line = `pub mod ${module};`;
  const next = modules.find(([, name]) => name! > module);
  if (next) {
    // Its attributes and comments stay with it.
    const before = text.slice(0, next.index).replace(/(?:^[ \t]*(?:#\[|\/\/(?!!)).*\n)+$/m, '');
    return `${before}${line}\n${text.slice(before.length)}`;
  }
  const last = modules.at(-1);
  if (!last) return `${text && `${text.trimEnd()}\n\n`}${line}\n`;
  const end = last.index + last[0].length;
  return `${text.slice(0, end)}\n${line}${text.slice(end)}`;
}

/** A route at the end, but before the fallback. `undefined` when there is no `fn routes`. */
export function addRoute(text: string, address: string, module: string): string | undefined {
  const start = /\bfn routes\(\s*(\w+)\s*:\s*&mut\s+[\w:]*Router\s*,?\s*\)\s*\{/.exec(text);
  if (!start) return undefined;
  const open = start.index + start[0].length - 1;
  const end = closing(text, open);
  if (end < 0) return undefined;
  const body = text.slice(open + 1, end);
  // Not that of a group, whose prefix and middleware the page would get.
  const fallbacks = body.matchAll(new RegExp(`\\n(?:[ \\t]*//.*\\n)*[ \\t]*${start[1]}\\s*\\.fallback\\(`, 'g'));
  const fallback = [...fallbacks].find(({ index }) => closing(`{${body.slice(0, index)}\n}`, 0) === index + 2);
  const at = body.slice(0, fallback?.index ?? body.length).trimEnd().length;

  // One line of names can take another. Otherwise the route has the whole path.
  let head = text.slice(0, open + 1);
  let handler = `crate::http::handlers::${module}`;
  const imported = /^use crate::http::handlers::(?:\{([\w, ]+)\}|(\w+));$/m.exec(head);
  if (imported) {
    const names = [...(imported[1] ?? imported[2]!).split(',').map((name) => name.trim()).filter(Boolean), module].sort();
    const line = `use crate::http::handlers::{${names.join(', ')}};`;
    if (line.length <= 100) {
      head = head.replace(imported[0], line);
      handler = module;
    }
  }
  const route = `\n    ${start[1]}.get("${address}", ${handler}::show);`;
  return `${head}${body.slice(0, at)}${route}${body.slice(at) || '\n'}${text.slice(end)}`;
}

/** Makes a page in the app in `root`. Throws, before it writes anything, when it cannot. */
export function makePage(root: string, name: string, path?: string): Outcome & { address: string } {
  const read = (file: string) => (existsSync(join(root, file)) ? readFileSync(join(root, file), 'utf8') : undefined);
  if (!/^[A-Z][A-Za-z\d]*$/.test(name)) throw new Error(`The name of a page starts with a capital and has only letters and digits, such as VenueReview. This is ${JSON.stringify(name)}.`);
  const address = path ?? `/${words(name, '-')}`;
  if (!/^\/[^\s"\\?#]*$/.test(address)) throw new Error(`--path starts with a slash, such as /venues/new. This is ${JSON.stringify(address)}.`);
  if (!rustFiles(join(root, 'src')).some((file) => readFileSync(file, 'utf8').includes('inertia_rsc::install!'))) throw new Error('This app does not use inertia-rsc yet. Run `npx inertia-rsc init` first.');
  const modules = read(MODULES);
  if (modules === undefined) throw new Error(`There is no ${MODULES}. This command knows only the folders of Laravel's starter app.`);
  const routes = read(ROUTES);
  if (routes?.includes(`"${address}"`)) throw new Error(`${ROUTES} already has a route for ${address}. Give the page another address with --path.`);

  const snake = words(name, '_');
  const module = RESERVED.has(snake) ? `${snake}_page` : snake;
  const title = words(name, ' ').replace(/^./, (first) => first.toUpperCase());
  const app = read('resources/js/app.tsx');
  const typed = app !== undefined;
  const tab = /^[ \t]+(?=\S)/m.exec(app ?? read('resources/js/app.jsx') ?? '')?.[0] ?? '    ';

  const files: [string, string][] = [
    [
      `resources/rsx/${module}.rsx`,
      `use inertia_rsc::Node;

pub fn page() -> Node {
    <main>
        <h1>${title}</h1>
    </main>
}
`,
    ],
    [
      `${HANDLERS}/${module}.rs`,
      `use inertia_rsc::Rsc;
use laravel::inertia::{self, Page, props};

inertia_rsc::rsx_mod!(${module});

pub async fn show(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(${module}::page()).await?;
    Ok(inertia::render("${name}", props! { content => content }))
}
`,
    ],
    [
      `resources/js/pages/${name}.${typed ? 'tsx' : 'jsx'}`,
      `import { Rsc${typed ? ', type ServerContent' : ''} } from 'inertia-rsc';

export default function ${name}({ content }${typed ? ': { content: ServerContent }' : ''}) {
${tab}return <Rsc content={content} />;
}
`,
    ],
  ];
  const taken = files.find(([file]) => existsSync(join(root, file)));
  if (taken) throw new Error(`${taken[0]} is already there. Nothing was written.`);
  if (addModule(modules, module) === modules || existsSync(join(root, HANDLERS, module))) throw new Error(`${HANDLERS} already has a module ${module}. Nothing was written.`);

  const left: string[] = [];
  files.push([MODULES, addModule(modules, module)]);
  const routed = routes === undefined ? undefined : addRoute(routes, address, module);
  if (routed === undefined) left.push(`add this to your routes: route.get("${address}", crate::http::handlers::${module}::show);`);
  else files.push([ROUTES, routed]);

  for (const [file, text] of files) {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), text);
  }
  return { changed: files.map(([file]) => file), left, address };
}
