// A registry for npm and for cargo on this computer. It has the packages of this library from some folders that
// tests/pack.sh made, and sends whoever asks for another package to the real registries. It only reads from them.
//
//   node server.mjs <file for the port> <folder of a version>…   the last folder is `latest`
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';

const NPM = 'https://registry.npmjs.org';
const INDEX = 'https://index.crates.io';
const CRATES = 'https://static.crates.io/crates';

const [, , portFile, ...folders] = process.argv;
/** What to answer, by address. `{host}` in a text is this server. */
const own = new Map();
const entries = new Map();
const packages = {};
let latest;

const filesIn = (folder, end) => readdirSync(folder).filter((file) => file.endsWith(end));

for (const folder of folders) {
  const [archive] = filesIn(folder, '.tgz');
  const bytes = readFileSync(join(folder, archive));
  const manifest = JSON.parse(execFileSync('tar', ['xzOf', join(folder, archive), 'package/package.json'], { encoding: 'utf8' }));
  latest = manifest.version;
  packages[latest] = {
    ...manifest,
    dist: { tarball: `{host}/own/${archive}`, integrity: `sha512-${createHash('sha512').update(bytes).digest('base64')}`, shasum: createHash('sha1').update(bytes).digest('hex') },
  };
  own.set(`/own/${archive}`, bytes);

  for (const file of filesIn(join(folder, 'archives'), '.crate')) {
    const made = readFileSync(join(folder, 'archives', file));
    const unpacked = join(folder, 'crates', file.replace(/\.crate$/, ''), 'Cargo.toml');
    const said = execFileSync('cargo', ['metadata', '--no-deps', '--offline', '--format-version', '1', '--manifest-path', unpacked], { encoding: 'utf8' });
    const { name, version, dependencies, features, links, rust_version } = JSON.parse(said).packages[0];
    const deps = dependencies.map((dependency) => ({
      name: dependency.rename ?? dependency.name,
      package: dependency.rename ? dependency.name : null,
      req: dependency.req,
      features: dependency.features,
      optional: dependency.optional,
      default_features: dependency.uses_default_features,
      target: dependency.target,
      kind: dependency.kind ?? 'normal',
      registry: null,
    }));
    const entry = { name, vers: version, deps, cksum: createHash('sha256').update(made).digest('hex'), features: {}, features2: features, yanked: false, links, rust_version, v: 2 };
    entries.set(name, `${entries.get(name) ?? ''}${JSON.stringify(entry)}\n`);
    own.set(`/crates/${name}/${version}`, made);
  }
}

own.set('/inertia-rsc', JSON.stringify({ name: 'inertia-rsc', 'dist-tags': { latest }, versions: packages }));
own.set('/index/config.json', JSON.stringify({ dl: '{host}/crates/{crate}/{version}' }));
for (const [name, lines] of entries) own.set(`/index/${name.slice(0, 2)}/${name.slice(2, 4)}/${name}`, lines);

const server = createServer(async ({ url, headers, method }, response) => {
  const mine = own.get(url);
  if (mine !== undefined) {
    console.log(`own ${url}`);
    return response.end(typeof mine === 'string' ? mine.replaceAll('{host}', `http://${headers.host}`) : mine);
  }
  if (method !== 'GET' && method !== 'HEAD') return response.writeHead(405).end();
  const [, name, version] = /^\/crates\/([^/]+)\/([^/]+)$/.exec(url) ?? [];
  if (name) return response.writeHead(302, { location: `${CRATES}/${name}/${name}-${version}.crate` }).end();
  if (!url.startsWith('/index/')) return response.writeHead(302, { location: NPM + url }).end();
  // Cargo does not follow another address here.
  try {
    const answer = await fetch(INDEX + url.slice('/index'.length), { signal: AbortSignal.timeout(20_000) });
    response.writeHead(answer.status).end(Buffer.from(await answer.arrayBuffer()));
  } catch {
    response.writeHead(503).end(); // Cargo asks again.
  }
});
server.listen(0, '127.0.0.1', () => writeFileSync(portFile, String(server.address().port)));
