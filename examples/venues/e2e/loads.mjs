// Loads the first page some thousand times, and wants each one whole: what goes wrong once in hundreds of loads is seen by nobody
// otherwise. It starts Node itself, in three ways. Alone, and only in production: SUITES=loads ./run.sh
//
//   LOADS_SECONDS=300 SUITES=loads ./run.sh    longer than the usual minute
import { spawn, spawnSync } from 'node:child_process';

import { BASE_URL, check, finish, info } from './support.mjs';

const SECONDS = Number(process.env.LOADS_SECONDS ?? 60);
const SSR_URL = 'http://127.0.0.1:13714';
const LOADERS = 128; // Most of a page is waiting for its data, so this is no heavy load.
/** So long may a page take. Its slowest part takes about a second. */
const LIMIT = 10_000;
const PARTS = 6;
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

let node;
async function startNode(...options) {
  node = spawn(process.execPath, [...options, 'bootstrap/ssr/app.js'], { stdio: 'ignore', env: { ...process.env, NODE_ENV: 'production' } });
  for (let tries = 0; tries < 200; tries++) {
    if (await fetch(`${SSR_URL}/health`).then(({ ok }) => ok, () => false)) return;
    await pause(50);
  }
  throw new Error('Node does not start');
}
async function stopNode() {
  const ended = new Promise((resolve) => node.once('exit', resolve));
  node.kill('SIGKILL');
  await ended;
}

/** Counts pages until the time is over, some at once. `wait`: how long a loader rests after each. */
async function load(seconds, wait = () => 0) {
  const until = Date.now() + seconds * 1000;
  const seen = { pages: 0, failed: 0, noHtml: 0, fewParts: 0, fewRows: 0, slowest: 0 };
  const loader = async () => {
    while (Date.now() < until) {
      const started = Date.now();
      const html = await fetch(BASE_URL, { signal: AbortSignal.timeout(LIMIT) }).then((response) => (response.ok ? response.text() : undefined)).catch(() => undefined);
      seen.pages++;
      seen.slowest = Math.max(seen.slowest, Date.now() - started);
      if (html === undefined) seen.failed++;
      else {
        const inHtml = html.split(/<p class="rating">★ \d/).length - 1;
        if (!html.includes('data-server-rendered="true"')) seen.noHtml++;
        else if (inHtml !== PARTS) seen.fewParts++;
        // The browser draws from these what has no HTML.
        if (html.split('★').length - 1 - inHtml !== PARTS) seen.fewRows++;
      }
      await pause(wait());
    }
  };
  await Promise.all(Array.from({ length: LOADERS }, loader));
  return seen;
}
const told = ({ pages, failed, noHtml, fewParts, fewRows, slowest }) => `${pages} pages: ${failed} failed, ${noHtml} without HTML, ${fewParts} without the HTML of a slow part, ${fewRows} without the content of one; the slowest took ${slowest} ms`;
const isWhole = (seen) => seen.pages > 50 && seen.failed + seen.noHtml + seen.fewParts + seen.fewRows === 0;

const megabytes = (pid) => Math.round(Number(spawnSync('ps', ['-o', 'rss=', '-p', String(pid)], { encoding: 'utf8' }).stdout) / 1024);

await fetch(`${SSR_URL}/shutdown`).catch(() => {}); // The one of run.sh.
await pause(300);
try {
  await startNode();
  await load(SECONDS / 6); // What both need once is there after this.
  const memory = () => ({ app: megabytes(process.env.APP_PID), node: megabytes(node.pid) });
  const before = memory();
  const steady = await load(SECONDS / 3);
  const after = memory();
  check('each of many pages is whole', isWhole(steady), told(steady));
  for (const program of ['app', 'node']) {
    check(`the memory of the ${program} does not keep growing`, before[program] > 0 && after[program] < before[program] * 1.5 + 30, `${before[program]} MB, and ${after[program]} MB after ${steady.pages} pages more`);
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
  const killed = await load(SECONDS / 4);
  over = true;
  await killing;
  check('when Node is killed, each page still comes, with the content of its slow parts', killed.pages > 50 && killed.failed + killed.fewRows === 0, `killed ${times} times; ${told(killed)}`);
  if (killed.noHtml + killed.fewParts === 0) info('no page was hit by the end of Node', 'then this part has shown little');
  const again = await load(1);
  check('and the next pages are whole again', isWhole(again), told(again));
} finally {
  node?.kill('SIGKILL');
}
finish();
