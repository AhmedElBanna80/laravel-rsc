// Which functions of the browser does the package use, and since when do browsers have them? MDN's data says so. The checks
// in a browser run in new ones, and would not notice. What is newer in JavaScript itself, such as `toSorted`, TypeScript
// refuses: `lib` in tsconfig.json is ES2022.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { test } from 'node:test';

import bcd from '@mdn/browser-compat-data' with { type: 'json' };
import * as ts from 'typescript/sync';
import { isIdentifier, isPropertyAccessExpression } from 'typescript/ast/is';

const root = new URL('../..', import.meta.url).pathname;

/** The oldest browsers that the README names. */
const OLDEST = { chrome: 112, edge: 112, firefox: 114, safari: 16.4, safari_ios: 16.4 };
/** Newer, but the code asks first whether the browser has it. */
const ASKS_FIRST = ['Element.checkVisibility in announcer.ts', 'requestIdleCallback in script.tsx'];
/** What TypeScript calls by another name than MDN, or finds in a part of it. */
const ALSO = {
  WindowOrWorkerGlobalScope: ['Window'],
  ChildNode: ['Element'],
  ElementCSSInlineStyle: ['HTMLElement'],
  ParentNode: ['Element'],
  Element: ['Node'],
  Body: ['Response'],
  CSSStyleDeclarationBase: ['CSSStyleDeclaration'],
  Console: ['console'],
  HTMLOrSVGElement: ['HTMLElement'],
  HTMLOrSVGOrMathMLElement: ['HTMLElement'],
  NavigatorOnLine: ['Navigator'],
  NodeListOf: ['NodeList'],
  ReadableStreamGenericReader: ['ReadableStreamDefaultReader'],
  ReadonlyArray: ['Array'],
  PromiseLike: ['Promise'],
};
/** Not in MDN's data by any name, and as old as JavaScript, its iterators or the first browsers. */
const OLD = ['value', 'done', 'IteratorYieldResult.value', 'Object.prototype', 'GlobalEventHandlers.onload', 'GlobalEventHandlers.onerror'];

/** The files that run in a browser: not those for Node, and not those for tests. */
const files = () =>
  readdirSync(join(root, 'js/src'))
    .filter((file) => /\.tsx?$/.test(file) && !file.endsWith('.d.ts') && !['flight-node.ts', 'rust-view.ts', 'playwright.ts'].includes(file))
    .map((file) => join(root, 'js/src', file))
    .filter((file) => !readFileSync(file, 'utf8').includes("from 'node:"));

/** MDN's entry for a name: of an interface, or on its own. */
function entry(owner, name) {
  const places = [...[owner || 'Window', ...(ALSO[owner] ?? [])].flatMap((own) => [bcd.api[own], bcd.javascript.builtins[own]]), ...(owner ? [] : [bcd.api, bcd.javascript.builtins])];
  // A target of events says so itself only where it differs.
  if (/EventListener$|^dispatchEvent$/.test(name)) places.push(bcd.api.EventTarget);
  return places.map((place) => (place?.[name] ?? place?.[`${name}_static`])?.__compat).find(Boolean);
}

/** Does this browser have it, without a prefix, a flag or a part that is missing? */
function has(compat, browser) {
  const plain = [compat.support[browser]].flat().find((one) => one.version_added && !one.version_removed && !one.flags && !one.prefix && !one.alternative_name && !one.partial_implementation);
  return Number.parseFloat(String(plain?.version_added).replace('≤', '')) <= OLDEST[browser];
}

/** What is newer than the oldest browsers, and what MDN does not know by this name. */
function newer(paths) {
  const api = new ts.API({ cwd: root });
  const found = new Set();
  const unknown = new Set();
  let looked = 0;
  try {
    const program = api.createProgram(paths, { ...api.parseConfigFile(join(root, 'tsconfig.json')).options, noEmit: true });
    const { checker } = program.getProject();
    for (const path of paths) {
      const visit = (node) => {
        if (isIdentifier(node)) {
          const symbol = checker.getSymbolAtLocation(node);
          const isOfBrowser = symbol?.declarations.some((handle) => /\/lib\.[\w.]+\.d\.ts$/.test(handle.path));
          if (isOfBrowser && (symbol.flags & ts.SymbolFlags.Value)) {
            looked++;
            const on = isPropertyAccessExpression(node.parent) && node.parent.name === node ? node.parent.expression : undefined;
            const parent = (symbol.getParent()?.name ?? '').replace(/(?<=.)Constructor$/, '');
            // `URL.parse` is in an object without a name.
            const owner = parent.startsWith('__') ? (on && isIdentifier(on) ? on.text : '') : parent;
            const name = owner ? `${owner}.${symbol.name}` : symbol.name;
            const compat = entry(owner, symbol.name);
            const where = `${name} in ${basename(path)}`;
            if (!compat) OLD.includes(name) || symbol.name.startsWith('__') || unknown.add(where);
            else if (!Object.keys(OLDEST).every((browser) => has(compat, browser))) found.add(where);
          }
        }
        node.forEachChild(visit);
      };
      visit(program.getSourceFile(path));
    }
  } finally {
    api.close();
  }
  return { found: [...found].sort(), unknown: [...unknown], looked };
}

test('the package uses nothing that the oldest browsers lack', () => {
  const { found, unknown, looked } = newer(files());
  assert.deepEqual(found, ASKS_FIRST);
  assert.deepEqual(unknown, [], 'MDN has these by another name: add it to ALSO');
  assert.ok(looked > 1000, `${looked} names of the browser`);
});

test('a newer function is found', () => {
  const file = join(root, 'js/src/.newer.ts');
  writeFileSync(
    file,
    `export const all = (params: URLSearchParams, box: Element) => [
  params.size, URL.canParse('/'), box.checkVisibility(), new AbortController().signal, fetch('/'),
];`,
  );
  try {
    const names = newer([file]).found.map((one) => one.replace(' in .newer.ts', ''));
    assert.deepEqual(names, ['Element.checkVisibility', 'URL.canParse', 'URLSearchParams.size']);
  } finally {
    rmSync(file);
  }
});
