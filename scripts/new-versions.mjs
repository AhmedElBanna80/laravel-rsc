// Is there a newer version of what this library works with than it accepts? `node scripts/new-versions.mjs`
import { readFileSync } from 'node:fs';

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');
const { peerDependencies } = JSON.parse(read('package.json'));
const cargo = read('Cargo.toml');
const crates = Object.fromEntries(['laravel-rust', 'takumi'].map((name) => [name, new RegExp(`^${name} = (?:"|\\{ version = ")([^"]+)`, 'm').exec(cargo)[1]]));

async function json(url) {
  const answer = await fetch(url, { headers: { 'user-agent': 'new-versions-check' }, signal: AbortSignal.timeout(20_000) });
  if (!answer.ok) throw new Error(`${url} answered with status ${answer.status}`);
  return answer.json();
}
const npm = async (name) => (await json(`https://registry.npmjs.org/${name}/latest`)).version;
const rust = Number(/^channel = "1\.(\d+)/m.exec(read('rust-toolchain.toml'))[1]);
/** The newest that the Rust of this repository can build. */
const crate = async (name) => {
  const { versions } = await json(`https://crates.io/api/v1/crates/${name}`);
  const builds = ({ rust_version }) => !rust_version || Number(rust_version.split('.')[1]) <= rust;
  const usable = versions.filter((version) => !version.yanked && !version.num.includes('-') && builds(version));
  return usable.map(({ num }) => num).sort((a, b) => b.localeCompare(a, 'en', { numeric: true }))[0];
};

/** Of the ranges in use here: `^1.2.0`, `=1.2.3`, `1.2.3` in npm, and `0.7` in cargo. */
function accepts(range, version, exact) {
  const [major, minor = 0, patch = 0] = range.replace(/^[\^=]/, '').split(/[.-]/).map(Number);
  const [newMajor, newMinor, newPatch] = version.split(/[.-]/).map(Number);
  if (range.startsWith('=') || (exact && !range.startsWith('^'))) return range.replace('=', '') === version;
  if (newMajor !== major) return false;
  return major > 0 ? newMinor > minor || (newMinor === minor && newPatch >= patch) : newMinor === minor;
}

const found = await Promise.all([
  ...Object.entries(peerDependencies).map(async ([name, range]) => ({ name, range, version: await npm(name), exact: true })),
  ...Object.entries(crates).map(async ([name, range]) => ({ name, range, version: await crate(name), exact: false })),
]);
let behind = 0;
for (const { name, range, version, exact } of found) {
  const fine = accepts(range, version, exact);
  if (!fine) behind++;
  console.log(`${fine ? 'ok ' : 'NEW'}  ${name.padEnd(26)} accepts ${range.padEnd(12)} newest ${version}`);
}
process.exitCode = behind > 0 ? 1 : 0;
