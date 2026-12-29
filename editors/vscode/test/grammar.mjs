// The colours, with the Rust grammar that VS Code brings.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { downloadAndUnzipVSCode } from '@vscode/test-electron';

const require = createRequire(import.meta.url);
const textmate = require('vscode-textmate');
const oniguruma = require('vscode-oniguruma');
const { closingTag } = require('../closing.js');

const here = dirname(fileURLToPath(import.meta.url));
const code = await downloadAndUnzipVSCode();
const root = code.includes('.app/') ? join(code.slice(0, code.indexOf('.app/') + 5), 'Contents/Resources/app') : join(dirname(code), 'resources/app');
await oniguruma.loadWASM(readFileSync(require.resolve('vscode-oniguruma/release/onig.wasm')).buffer);
const files = { 'source.rsx': join(here, '../syntaxes/rsx.tmLanguage.json'), 'source.rust': join(root, 'extensions/rust/syntaxes/rust.tmLanguage.json') };
const registry = new textmate.Registry({
  onigLib: Promise.resolve({ createOnigScanner: (sources) => new oniguruma.OnigScanner(sources), createOnigString: (text) => new oniguruma.OnigString(text) }),
  loadGrammar: async (scope) => (files[scope] ? textmate.parseRawGrammar(readFileSync(files[scope], 'utf8'), files[scope]) : null),
});
const grammar = await registry.loadGrammar('source.rsx');

/** `[text, scopes]` of each token. */
function tokens(text) {
  let stack = textmate.INITIAL;
  return text.split('\n').flatMap((line) => {
    const { tokens, ruleStack } = grammar.tokenizeLine(line, stack);
    stack = ruleStack;
    return tokens.map(({ startIndex, endIndex, scopes }) => [line.slice(startIndex, endIndex), scopes.slice(1).join(' ')]);
  });
}
const has = (all, text, scope) => assert.ok(all.some(([token, scopes]) => token.trim() === text && scopes.includes(scope)), `${text} is not ${scope}:\n${all.map((token) => token.join('  ->  ')).join('\n')}`);
const hasNot = (all, scope) => assert.ok(!all.some(([, scopes]) => scopes.includes(scope)), `there is ${scope}:\n${all.map((token) => token.join('  ->  ')).join('\n')}`);

const page = tokens(`pub fn page(venue: &Venue) -> Node {
    let names: Vec<Place> = vec![];
    <main className="page" key={venue.id}>
        Don't wait // for it &amp; "go"
        {names.iter().map(|name| <li key={name.id}>{&name.text}</li>)}
        <Card venue={Venue { id: 1 }} open />
    </main>
}
fn after(count: u32) -> bool { count < 3 && count > 1 }`);
has(page, 'main', 'entity.name.tag.rsx');
has(page, 'Card', 'support.class.component.rsx');
has(page, 'li', 'entity.name.tag.rsx');
has(page, 'className', 'entity.other.attribute-name.rsx');
has(page, 'open', 'entity.other.attribute-name.rsx');
has(page, 'page', 'string.quoted.double');
has(page, "Don't wait // for it", 'string.unquoted.text.rsx');
has(page, '&amp;', 'constant.character.entity');
has(page, 'iter', 'entity.name.function');
has(page, '1', 'constant.numeric');
// The tag is over: this is Rust again.
has(page, 'fn', 'keyword.other.fn');
assert.ok(page.filter(([token]) => token === 'after').every(([, scopes]) => !scopes.includes('rsx')));
assert.ok(page.filter(([token]) => token === 'Place').every(([, scopes]) => !scopes.includes('rsx')));

for (const rust of ['let a = <T as Trait>::new();', 'let a = b < c;', 'if n <LIMIT { a() }', 'fn f<T: Into<String>>(a: T) {}', 'let s = "<p>text</p>"; // <p>', 'impl<T> Of<T> for A {}', 'let a = x.collect::<Vec<Place>>();']) hasNot(tokens(rust), 'rsx');
has(tokens('fn f() -> Node { <Card {..props} /> }'), 'Card', 'support.class.component');
has(tokens('fn f() -> Node { <><p>a</p></> }'), 'p', 'entity.name.tag');

// Real markup: each file ends outside of all tags.
for (const app of ['venues', 'movies', 'gallery']) {
  const folder = join(here, `../../../examples/${app}/resources/rsx`);
  for (const file of readdirSync(folder, { recursive: true, encoding: 'utf8' }).filter((file) => file.endsWith('.rsx'))) {
    const last = tokens(`${readFileSync(join(folder, file), 'utf8')}\nfn after_all() {}`).filter(([token]) => token === 'after_all');
    assert.ok(last.length === 1 && !last[0][1].includes('rsx'), `${app}/${file} does not end outside of its tags: ${last}`);
  }
}

assert.equal(closingTag('    <Card title="a > b" x={y.map(|z| { z })}>', ''), '</Card>');
assert.equal(closingTag('<p>', ''), '</p>');
assert.equal(closingTag('<a href="https://x.test">', ''), '</a>');
for (const text of ['<Card />', 'Vec<Place>', 'items.map(|x| x =>', 'fn a() ->', '</p>', 'if a < b && c >', 'x::<Place>', 'let x: <T as Trait>', 'impl <T>', 'for <T>', '    // see <p>']) assert.equal(closingTag(text, ''), undefined, text);
assert.equal(closingTag('<p>', '</p>'), undefined);
console.log('The grammar and the closing tags are fine.');
