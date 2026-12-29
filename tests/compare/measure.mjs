// Run by run.sh, with the process ids of each server.
import { execFileSync } from 'node:child_process';
import { gzipSync } from 'node:zlib';

const [ours, next, bun] = process.argv.slice(2).map((ids) => ids.split(',').filter(Boolean));
const RUNS = 101;
const SECONDS = 4;
const AT_ONCE = 16;

const text = await (await fetch('http://127.0.0.1:8000/measure/rsc?rows=10')).text();
const { version } = JSON.parse(/<script[^>]*data-page=[^>]*>([^<]*)</.exec(text)[1]);
const servers = [
  { name: 'This library', ids: ours, url: 'http://127.0.0.1:8000/measure/rsc', visit: { 'X-Inertia': 'true', 'X-Inertia-Version': version, 'X-Requested-With': 'XMLHttpRequest' } },
  { name: 'Next.js on Node', ids: next, url: 'http://127.0.0.1:3001/measure', visit: { RSC: '1' } },
  ...(bun.length > 0 ? [{ name: 'Next.js on Bun', ids: bun, url: 'http://127.0.0.1:3002/measure', visit: { RSC: '1' } }] : []),
];

async function answer(server, rows, headers) {
  const started = performance.now();
  const response = await fetch(`${server.url}?rows=${rows}`, { headers });
  const body = await response.text();
  if (response.status !== 200 || !body.includes(`Venue number ${rows}`)) throw new Error(`${server.name} answered ${response.status} without the rows`);
  return { time: performance.now() - started, body };
}
async function middle(server, rows, headers) {
  const times = [];
  for (let run = -30; run < RUNS; run++) {
    const { time } = await answer(server, rows, headers);
    if (run >= 0) times.push(time);
  }
  return times.sort((a, b) => a - b)[RUNS >> 1];
}
function perSecond(server, rows, headers) {
  const lines = Object.entries(headers).flatMap(([name, value]) => ['-H', `${name}: ${value}`]);
  const said = execFileSync('ab', ['-q', '-k', '-l', '-t', String(SECONDS), '-n', '1000000', '-c', String(AT_ONCE), ...lines, `${server.url}?rows=${rows}`], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
  const wrong = Number(/Failed requests:\s+(\d+)/.exec(said)[1]) + Number(/Non-2xx responses:\s+(\d+)/.exec(said)?.[1] ?? 0);
  if (wrong > 0) throw new Error(`${server.name}: ${wrong} answers failed`);
  return Number(/Requests per second:\s+([\d.]+)/.exec(said)[1]);
}
const memory = ({ ids }) => execFileSync('ps', ['-o', 'rss=', '-p', ids.join(',')], { encoding: 'utf8' }).trim().split('\n').reduce((sum, line) => sum + Number(line) / 1000, 0);
const kb = (body) => `${(Buffer.byteLength(body) / 1000).toFixed(1)} kB (${(gzipSync(body).length / 1000).toFixed(1)} kB)`;

const row = (name, cells) => console.log(`| ${name} | ${cells.join(' | ')} |`);
const each = async (work) => {
  const cells = [];
  for (const server of servers) cells.push(await work(server));
  return cells;
};
const atStart = servers.map(memory);
for (const rows of [10, 1000]) {
  console.log(`\n**${rows} rows**\n`);
  row('', servers.map(({ name }) => name));
  row('---', servers.map(() => '---'));
  for (const [what, headers] of [['First visit', () => ({})], ['Navigation', ({ visit }) => visit]]) {
    row(`${what}: size (compressed)`, await each(async (server) => kb((await answer(server, rows, headers(server))).body)));
    row(`${what}: one at a time`, await each(async (server) => `${(await middle(server, rows, headers(server))).toFixed(1)} ms`));
    row(`${what}: answers a second`, await each((server) => Math.round(perSecond(server, rows, headers(server))).toLocaleString('en')));
  }
}
console.log('\n**Memory of the server**\n');
row('', servers.map(({ name }) => name));
row('---', servers.map(() => '---'));
row('Just started', atStart.map((mb) => `${mb.toFixed(0)} MB`));
row('After all this', servers.map((server) => `${memory(server).toFixed(0)} MB`));
