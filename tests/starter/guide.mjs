// Puts the files of the guide for coding agents into the app in the folder given as argument. Each block of code
// there is a whole file, and its first line says where it goes. `make page Profile` has made the page already.
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const app = process.argv[2];
const guide = readFileSync(join(app, 'node_modules/inertia-rsc/js/agents/guide.md'), 'utf8');
const files = [...guide.matchAll(/^```\w+\n\/\/ (\S+)\n([\s\S]*?)^```$/gm)];
const blocks = guide.match(/^```\w/gm).length;
if (files.length !== blocks) throw new Error(`${blocks - files.length} blocks of the guide do not say their file.`);
for (const [, file, text] of files) {
  mkdirSync(dirname(join(app, file)), { recursive: true });
  writeFileSync(join(app, file), text);
}
for (const line of ['pub mod actions;', 'route.get("/profile", profile::show);']) {
  if (!guide.includes(line)) throw new Error(`The guide no longer says ${line}`);
}
appendFileSync(join(app, 'src/lib.rs'), 'pub mod actions;\n');
console.log(`${files.length} files of the guide are in the app.`);
