// The exchange between Rust and Inertia's Node process. Run with `npm test`.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { connect } from 'node:net';
import { createInterface } from 'node:readline';
import test from 'node:test';
import { setTimeout as pause } from 'node:timers/promises';
import { setFlagsFromString } from 'node:v8';
import { runInNewContext } from 'node:vm';

import { createElement, Suspense } from 'react';

import './plugin.mjs';

const { renderPages } = await import('../dist/server.js');
const { Rsc } = await import('../dist/index.js');

const Page = ({ content }) => createElement('main', null, createElement(Rsc, { content }));
const render = renderPages({ resolve: () => Page });
const message = ($rsc) => render({ component: 'slow parts', props: {}, url: '', $rsc });
const pageOf = (content) => ({ component: 'Page', url: '/', version: null, props: { errors: {}, content: { $rsc: 2, build: 'b', dev: false, url: '/', ...content } } });
const visit = (content) => render(pageOf(content));

/** A page with a fallback, whose slow part is row 2. */
const SLOW = '1:"$Sreact.suspense"\n0:["$","$1",null,{"fallback":["$","i",null,{"children":"Loading"}],"children":"$L2"}]\n';
const open = (id) => visit({ id, open: 1, flight: SLOW });

test('content without slow parts is rendered whole, without a mark', async () => {
  const { body } = await visit({ flight: '0:["$","p",null,{"children":"All of it"}]\n' });
  assert.match(body, /<main><p>All of it<\/p><\/main>/);
  assert.doesNotMatch(body, /rsc-html|<!--[0-9a-f-]{36}-->/);
});

test('a slow part becomes HTML when its row has come', async () => {
  const { body } = await open('one');
  assert.match(body, /<i>Loading<\/i>.*<!--rsc-html:one-->$/s);
  const waiting = message({ id: 'one', wait: true });
  await message({ id: 'one', rows: [[1, '2:["$","b",null,{"children":"Ready"}]\n'], [1, null]], end: true });
  let answer = await waiting;
  let html = answer.body;
  while (!answer.head.includes('done')) html += (answer = await message({ id: 'one', wait: true })).body;
  assert.match(html, /<b>Ready<\/b>/);
  assert.match(html, /<script nonce="one">/);
  assert.deepEqual(await message({ id: 'one', wait: true }), { head: ['done', 'gone'], body: '' });
});

/** How many of the pages that `make` renders are still in memory after it. */
async function kept(make) {
  setFlagsFromString('--expose-gc');
  const gc = runInNewContext('gc');
  const pages = [];
  for (let number = 0; number < 20; number++) pages.push(new WeakRef(await make(number)));
  for (let round = 0; round < 5; round++) {
    await new Promise((resolve) => setTimeout(resolve, 10));
    gc();
  }
  return pages.filter((page) => page.deref() !== undefined).length;
}

// They were kept for ten seconds, which is gigabytes on a busy site with large pages.
test('a page that is sent leaves the memory at once', async () => {
  const plain = await kept(async () => {
    const content = { $rsc: 2, build: 'b', dev: false, url: '/', flight: '0:["$","p",null,{"children":"All of it"}]\n' };
    await render({ component: 'Page', url: '/', version: null, props: { errors: {}, content } });
    return content;
  });
  assert.ok(plain <= 2, `${plain} of 20 pages without slow parts`);
  const slow = await kept(async (number) => {
    const id = `memory-${number}`;
    const content = { $rsc: 2, build: 'b', dev: false, url: '/', id, open: 1, flight: '1:"$Sreact.suspense"\n0:["$","$1",null,{"fallback":null,"children":"$L2"}]\n' };
    await render({ component: 'Page', url: '/', version: null, props: { errors: {}, content } });
    await message({ id, rows: [[1, '2:["$","b",null,{"children":"Ready"}]\n'], [1, null]], end: true });
    while (!(await message({ id, wait: true })).head.includes('done'));
    return content;
  });
  assert.ok(slow <= 2, `${slow} of 20 pages with slow parts`);
});

test('a process that has not rendered the page says so at once', async () => {
  assert.deepEqual(await message({ id: 'elsewhere', wait: true }), { head: ['done', 'gone'], body: '' });
});

// Rust would ask for the rest of it, and log that this process does not know the page.
test('a page whose slow parts are not drawn here has no mark', async () => {
  const content = { $rsc: 2, build: 'b', dev: false, url: '/', id: 'closed', open: 1, flight: '0:["$","p",null,{"children":"A closed dialog"}]\n' };
  const { body } = await render({ component: 'Page', url: '/', version: null, props: { errors: {}, content } });
  assert.match(body, /A closed dialog/);
  assert.ok(!body.includes('rsc-html'), body);
  assert.equal(globalThis.__rscRenderings.size, 0);
});

test('a page that Rust no longer asks about is given up', async (context) => {
  context.mock.timers.enable({ apis: ['setTimeout'] });
  await open('left');
  context.mock.timers.tick(30_000);
  context.mock.timers.tick(10_000);
  assert.equal(globalThis.__rscRenderings.size, 0);
});

test('rows that never complete a part do not keep the document open', async (context) => {
  context.mock.timers.enable({ apis: ['setTimeout'] });
  await open('stuck');
  await message({ id: 'stuck', rows: [], end: true });
  const waiting = message({ id: 'stuck', wait: true });
  context.mock.timers.tick(5_000);
  assert.ok((await waiting).head.includes('done'));
});

// Inertia's server mutes warnings during each request, and puts back what it found.
// That goes wrong when a request starts during another one and ends after it.
test('waiting for slow parts leaves warnings as they were', async () => {
  const warn = console.warn;
  const asInertia = async (work) => {
    const found = console.warn;
    console.warn = () => {};
    try {
      return await work();
    } finally {
      console.warn = found;
    }
  };
  await asInertia(() => open('warn'));
  const rows = asInertia(() => message({ id: 'warn', rows: [[1, '2:["$","b",null,{}]\n'], [1, null]], end: true }));
  const waiting = asInertia(() => message({ id: 'warn', wait: true }));
  await Promise.all([waiting, rows]);
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(console.warn, warn);
});

test('a component that waits forever in Node does not keep the page waiting', async (context) => {
  context.mock.timers.enable({ apis: ['setTimeout'] });
  const error = context.mock.method(console, 'error', () => {});
  const Forever = () => { throw new Promise(() => {}); };
  const page = renderPages({ resolve: () => () => createElement(Suspense, { fallback: 'Hold on' }, createElement(Forever)) });
  const rendered = page({ component: 'Page', url: '/', version: null, props: { errors: {} } });
  await new Promise((resolve) => setImmediate(() => setImmediate(resolve)));
  context.mock.timers.tick(4_000);
  assert.match((await rendered).body, /Hold on/);
  assert.deepEqual(error.mock.calls.map(({ arguments: [e] }) => e.message), ['The render was aborted by the server without a reason.']);
});

test('styles that a library has collected go before the HTML that needs them', async () => {
  const { useServerInsertedHTML } = await import('../dist/navigation.js');
  const { use } = await import('react');
  let fresh = [];
  let wake;
  const later = new Promise((resolve) => (wake = resolve));
  const Styled = ({ name }) => (fresh.push(`.${name}{color:red}`), createElement('b', { className: name }, name));
  const Slow = () => (use(later), createElement(Styled, { name: 'late' }));
  function WithStyles({ content }) {
    useServerInsertedHTML(() => {
      const css = fresh.join('');
      fresh = [];
      return css && createElement('style', null, css);
    });
    return createElement('main', null, createElement(Styled, { name: 'early' }), createElement(Suspense, { fallback: 'wait' }, createElement(Slow)), createElement(Rsc, { content }));
  }
  const page = renderPages({ resolve: () => WithStyles });
  const content = { $rsc: 2, build: 'b', dev: false, url: '/', id: 'css', open: 1, flight: '1:"$Sreact.suspense"\n0:["$","$1",null,{"fallback":"…","children":"$L2"}]\n' };
  const { head, body } = await page({ component: 'Page', url: '/', version: null, props: { errors: {}, content } });
  assert.ok(head.includes('<style>.early{color:red}</style>'), head.join());
  assert.doesNotMatch(body, /<style>/);
  wake();
  const answer = await message({ id: 'css', wait: true });
  assert.match(answer.body, /^<style>\.late\{color:red\}<\/style>.*<b class="late">/s);
  await message({ id: 'css', rows: [[1, '2:"x"\n'], [1, null]], end: true });
  assert.doesNotMatch((await message({ id: 'css', wait: true })).body, /<style>/);
});

test('with several Node processes, Rust can reach the one that has the page', async (t) => {
  const port = 13790;
  const primary = spawn(process.execPath, [new URL('several.mjs', import.meta.url).pathname, String(port)], { stdio: ['ignore', 'pipe', 'inherit'] });
  t.after(() => primary.kill());
  let started = 0;
  for await (const line of createInterface({ input: primary.stdout })) if (line.includes('server started') && ++started === 2) break;
  // A new connection each time: a process keeps the ones it has.
  const post = async (address, page) => (await fetch(address, { method: 'POST', headers: { Connection: 'close' }, body: JSON.stringify(page) })).json();
  const ports = new Set();
  for (let number = 0; number < 6; number++) {
    const id = `page${number}`;
    const page = pageOf({ id, open: 1, flight: SLOW });
    const { body } = await post(`http://127.0.0.1:${port}/render`, page);
    const own = new RegExp(`<!--rsc-html:${id}:(\\d+)-->$`).exec(body)?.[1];
    assert.ok(own, body);
    ports.add(own);
    const ask = ($rsc) => post(`http://127.0.0.1:${own}/render`, { component: 'slow parts', props: {}, url: '', $rsc: { id, ...$rsc } });
    await ask({ rows: [[1, '2:["$","b",null,{"children":"Ready"}]\n'], [1, null]], end: true });
    let html = '';
    for (let answer; !answer?.head.includes('done'); html += answer.body) answer = await ask({ wait: true });
    assert.match(html, /<b>Ready<\/b>/);
  }
  assert.equal(ports.size, 2, 'both processes made pages');
  for (const own of ports) {
    const nonsense = await fetch(`http://127.0.0.1:${own}/render`, { method: 'POST', headers: { Connection: 'close' }, body: 'null' });
    assert.equal(nonsense.status, 400);
    assert.deepEqual(await post(`http://127.0.0.1:${own}/render`, { $rsc: { id: 'gone', wait: true } }), { head: ['done', 'gone'], body: '' }, 'it goes on, and says that it does not know the page');
  }
});

test('Node does not close a connection that Rust may still use', async (t) => {
  // As Inertia's, which is made without a word to this package. It closes idle ones soon here.
  const server = createServer((_, response) => response.end('{}'));
  server.keepAliveTimeout = 50;
  server.keepAliveTimeoutBuffer = 0;
  await new Promise((listening) => server.listen(0, '127.0.0.1', listening));
  const socket = connect(server.address().port, '127.0.0.1');
  t.after(() => {
    socket.destroy();
    server.close();
  });
  let answers = '';
  let isClosed = false;
  socket.setEncoding('utf8').on('data', (text) => (answers += text)).on('close', () => (isClosed = true));
  const ask = () => socket.write('GET / HTTP/1.1\r\nHost: a\r\n\r\n');
  const answered = async (count) => {
    for (let waited = 0; answers.split('HTTP/1.1 200').length <= count && waited < 5000; waited += 20) await pause(20);
    assert.equal(answers.split('HTTP/1.1 200').length - 1, count, answers);
  };
  ask();
  await answered(1);
  await pause(500);
  assert.equal(isClosed, false);
  assert.ok(server.keepAliveTimeout > 90_000, 'longer than reqwest, which Rust uses');
  ask();
  await answered(2);
});

test('a Node process that crashes is started again', async (t) => {
  const port = 13791;
  const primary = spawn(process.execPath, [new URL('several.mjs', import.meta.url).pathname, String(port)], { stdio: ['ignore', 'pipe', 'pipe'] });
  t.after(() => primary.kill());
  let said = '';
  primary.stderr.on('data', (text) => (said += text));
  const lines = createInterface({ input: primary.stdout })[Symbol.asyncIterator]();
  const started = async (count) => {
    while (count > 0) if ((await lines.next()).value.includes('server started')) count--;
  };
  await started(2);
  const page = (word) => JSON.stringify(pageOf({ flight: `0:["$","p",null,{"children":"${word}"}]\n` }));
  const post = (word) => fetch(`http://127.0.0.1:${port}/render`, { method: 'POST', headers: { Connection: 'close' }, body: page(word) }).then((answer) => answer.text());
  // Both of them.
  await Promise.allSettled([post('crash'), post('crash')]);
  await started(2);
  assert.match(await post('fine'), /fine/);
  // With its port in use none can work, so this ends instead of trying for ever.
  const second = spawn(process.execPath, [new URL('several.mjs', import.meta.url).pathname, String(port)], { stdio: 'ignore' });
  t.after(() => second.kill());
  await new Promise((resolve) => second.once('exit', resolve));
  assert.match(said, /a crash[\s\S]*has stopped .*started again/);
});

test('processes that end before they can answer are not started for ever', async (t) => {
  const port = 13792;
  const primary = spawn(process.execPath, [new URL('several.mjs', import.meta.url).pathname, String(port), 'broken'], { stdio: ['ignore', 'pipe', 'pipe'] });
  t.after(() => primary.kill());
  let said = '';
  primary.stderr.on('data', (text) => (said += text));
  const ended = new Promise((resolve) => primary.once('exit', resolve));
  const lines = createInterface({ input: primary.stdout })[Symbol.asyncIterator]();
  for (let count = 2; count > 0; ) if ((await lines.next()).value.includes('server started')) count--;
  const body = JSON.stringify(pageOf({ flight: '0:["$","p",null,{"children":"crash"}]\n' }));
  const post = () => fetch(`http://127.0.0.1:${port}/render`, { method: 'POST', headers: { Connection: 'close' }, body });
  await Promise.allSettled([post(), post()]);
  assert.equal(await ended, 1);
  assert.match(said, /No other one is started/);
  assert.equal(said.match(/It is started again/g).length, 11, 'one line for each that is started');
});

test('without NODE_ENV=production, built scripts say so once', async () => {
  const run = (env) =>
    new Promise((resolve) => {
      const script = "await import('./js/test/plugin.mjs'); const { renderPages } = await import('./js/dist/server.js'); renderPages({ resolve: () => null }); renderPages({ resolve: () => null }); process.exit();";
      const child = spawn(process.execPath, ['--input-type=module', '-e', script], { cwd: new URL('../..', import.meta.url), env: { ...process.env, ...env } });
      let said = '';
      child.stderr.on('data', (data) => (said += data));
      child.on('close', () => resolve(said.match(/NODE_ENV=production/g)?.length ?? 0));
    });
  assert.deepEqual(await Promise.all([run({ NODE_ENV: '' }), run({ NODE_ENV: 'production' })]), [1, 0]);
});
