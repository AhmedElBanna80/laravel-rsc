// Loads the first page some thousand times, and wants each one whole: what goes wrong once in hundreds of loads is seen by nobody
// otherwise. It starts Node itself, in three ways. Alone, and only in production: SUITES=loads ./run.sh
//
//   LOADS_SECONDS=300 SUITES=loads ./run.sh    longer than the usual minute
import { spawn, spawnSync } from 'node:child_process';

import { BASE_URL, check, finish } from './support.mjs';

const SECONDS = Number(process.env.LOADS_SECONDS ?? 60);
const SSR_URL = 'http://127.0.0.1:13714';
const LOADERS = 128; // Most of a page is waiting for its data, so this is no heavy load.
/** So long may a page take. Its slowest part takes 1.5 seconds. */
const LIMIT = 10_000;
const RATINGS = 6;
/** So much more memory for each page is no leak, in kilobytes. */
const MORE = { app: 10, node: 10 };
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Node closes an idle connection after this time here, unless the library asks for more. So the moment in which it does comes often. */
const CLOSES = 100;
const CLOSING = `data:text/javascript,${encodeURIComponent(`
  import http from 'node:http';
  const { listen } = http.Server.prototype;
  http.Server.prototype.listen = function (...all) {
    Object.assign(this, { keepAliveTimeout: ${CLOSES}, keepAliveTimeoutBuffer: 0 });
    return listen.apply(this, all);
  };
`)}`;

/** Node tells what it still holds after its garbage is collected. The size of the whole process goes up and down by tens of megabytes. */
const TELLING = `data:text/javascript,${encodeURIComponent(`
  process.on('message', () => {
    gc();
    const { heapUsed, external } = process.memoryUsage();
    process.send((heapUsed + external) / 1024);
  });
`)}`;

let node;
async function startNode(...options) {
  node = spawn(process.execPath, [...options, 'bootstrap/ssr/app.js'], { stdio: ['ignore', 'ignore', 'ignore', 'ipc'], env: { ...process.env, NODE_ENV: 'production' } });
  for (let tries = 0; tries < 200; tries++) {
    if (await fetch(`${SSR_URL}/health`).then(({ ok }) => ok, () => false)) return;
    await pause(50);
  }
  throw new Error('Node does not start');
}
async function stopNode() {
  if (node.exitCode !== null || node.signalCode !== null) throw new Error(`Node has ended by itself, with ${node.exitCode ?? node.signalCode}`);
  const ended = new Promise((resolve) => node.once('exit', resolve));
  node.kill('SIGKILL');
  await ended;
}

/** Counts pages until the time is over, some at once. With `rest` in rounds: each starts that long after the last page of the one before. */
async function load(seconds, rest) {
  const until = Date.now() + seconds * 1000;
  const seen = { pages: 0, failed: 0, noHtml: 0, fewParts: 0, fewRows: 0, slowest: 0 };
  const visit = async () => {
    const started = Date.now();
    const html = await fetch(BASE_URL, { signal: AbortSignal.timeout(LIMIT) }).then((response) => (response.ok ? response.text() : undefined)).catch(() => undefined);
    seen.pages++;
    seen.slowest = Math.max(seen.slowest, Date.now() - started);
    if (html === undefined) return seen.failed++;
    const count = (text) => html.split(text).length - 1;
    const [ratings, free] = [count(/<p class="rating">★ \d/), count('<h2>Free this weekend</h2>')];
    if (!html.includes('data-server-rendered="true"')) seen.noHtml++;
    else if (ratings !== RATINGS || free !== 1) seen.fewParts++;
    // The browser draws from these what has no HTML.
    if (count('★') - ratings !== RATINGS || count('Free this weekend') - free !== 1) seen.fewRows++;
  };
  const loaders = Array.from({ length: LOADERS }, (_, at) => at);
  // Not all in one moment: a Mac refuses some of more than 128 new connections to a program, whatever that program is.
  await Promise.all(loaders.map(async (at) => {
    await pause(at * 5);
    do await visit();
    while (!rest && Date.now() < until);
  }));
  while (Date.now() < until) await Promise.all(loaders.map(() => pause(rest()).then(visit)));
  return seen;
}
const told = ({ pages, failed, noHtml, fewParts, fewRows, slowest }) => `${pages} pages: ${failed} failed, ${noHtml} without HTML, ${fewParts} without the HTML of a slow part, ${fewRows} without the content of one; the slowest took ${slowest} ms`;
const isWhole = (seen) => seen.pages > 50 && seen.failed + seen.noHtml + seen.fewParts + seen.fewRows === 0;

/** Of the app, in kilobytes. What `ps` says on a Mac lacks the memory that it has compressed, and a leak is there soon. */
function sizeOfApp() {
  const said = (program, ...words) => spawnSync(program, words, { encoding: 'utf8' }).stdout;
  if (process.platform === 'darwin') return Number(/phys_footprint: (\d+)/.exec(said('footprint', '-f', 'bytes', process.env.APP_PID))?.[1]) / 1024;
  return Number(said('ps', '-o', 'rss=', '-p', process.env.APP_PID));
}
async function memory() {
  const told = new Promise((resolve) => node.once('message', resolve));
  node.send('memory');
  return { app: sizeOfApp(), node: await told };
}

await fetch(`${SSR_URL}/shutdown`).catch(() => {}); // The one of run.sh.
await pause(300);
try {
  await startNode('--expose-gc', '--import', TELLING);
  await load(SECONDS / 6); // What both need once is there after this.
  // At first memory can grow until there is enough of it. What is lost with each page grows in the second half too.
  const first = await load(SECONDS / 5);
  const middle = await memory();
  const second = await load(SECONDS / 5);
  const end = await memory();
  check('each of many pages is whole', isWhole(first) && isWhole(second), `${told(first)}. Then ${told(second)}`);
  for (const program of ['app', 'node']) {
    const more = (end[program] - middle[program]) / second.pages;
    check(`the memory of ${program} does not keep growing`, middle[program] > 0 && end[program] > 0 && more < MORE[program], `${Math.round(end[program] / 1024)} MB, and ${more.toFixed(1)} KB more for each page`);
  }
  await stopNode();

  await startNode('--import', CLOSING);
  const closing = await load(SECONDS / 4, () => CLOSES - 2 + Math.random() * 4);
  check('also when Node closes its connections soon', isWhole(closing), told(closing));

  let over = false;
  let times = 0;
  const killing = (async () => {
    while (!over) {
      await pause(2000);
      await stopNode();
      await startNode();
      times++;
    }
  })();
  killing.catch(() => {}); // It is looked at below. Until then nothing may end this script: Node would stay.
  const killed = await load(SECONDS / 4);
  over = true;
  await killing;
  check('when Node is killed, each page still comes, with the content of its slow parts', killed.pages > 50 && killed.noHtml + killed.fewParts > 0 && killed.failed + killed.fewRows === 0, `killed ${times} times; ${told(killed)}`);
  const again = await load(1);
  check('and the next pages are whole again', isWhole(again), told(again));
} finally {
  node?.kill('SIGKILL');
}
finish();
