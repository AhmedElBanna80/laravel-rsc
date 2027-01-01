// The page of the README in a browser, and the messages that the README shows for mistakes.
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, finish, happens, hydrated, launch, watch } from '../../examples/venues/e2e/support.mjs';
import { blocks } from './place.mjs';

const app = process.argv[2];
const browser = await launch();
try {
  const page = await browser.newPage();
  const problems = watch(page);
  await page.goto('http://localhost:8000/venue');
  await page.waitForFunction(hydrated('button'));
  await page.getByRole('button', { name: '♡ Kasteel' }).click();
  check('the page of the README works', await happens(page.getByText('♥ Kasteel').waitFor({ timeout: 2000 })));
  check('no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
} finally {
  await browser.close();
}

/** Up to the README's `…`. The places are those in the README's own `pages.rsx`. */
const messages = blocks()
  // What a build prints about sizes is no message about a mistake.
  .filter(({ language, code }) => language === 'text' && !code.startsWith('inertia-rsc: the scripts of a page'))
  .flatMap(({ code }) => code.trim().split('\n'))
  .map((line) => line.replace(/^error: /, '').replace(/ …$/, ''));
const MISTAKES = [
  ['name={name}', 'name={name} title="x"', 'has no prop `title`'],
  ['name={name}', 'name={5u32}', '`u32` cannot be passed'],
  ['<FavoriteButton', '<FavoritButton', 'there is no <FavoritButton>'],
];
const file = join(app, 'resources/rsx/pages.rsx');
const good = readFileSync(file, 'utf8');
for (const [from, to, about] of MISTAKES) {
  writeFileSync(file, good.replace(from, to));
  const { stderr } = spawnSync('cargo', ['check', '--quiet', '--lib'], { cwd: app, encoding: 'utf8', env: { ...process.env, CARGO_TERM_COLOR: 'never' } });
  const said = messages.filter((message) => message.includes(about));
  const line = stderr.split('\n').find((one) => one.includes(about));
  check(`the message for a mistake: ${about}`, said.length === 1 && stderr.includes(said[0]), line ?? stderr.slice(0, 400));
  // Errors in types name the generated file, with the same line.
  check('  and it names the line', /rsx\/pages\.rsx?:7:/.test(stderr));
}
check('every message of the README is tried', messages.length === MISTAKES.length, messages.join(' | '));
finish();
