// What an app may notice of the HTTP client that takes the place of Inertia's own.
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import test from 'node:test';

// What the Vite plugin does.
registerHooks({
  load: (url, context, next) =>
    url.endsWith('/dist/clients.js')
      ? { format: 'module', shortCircuit: true, source: "export const clients = {}, build = 'b', dev = false;" }
      : next(url, context),
});

const { http, router } = await import('@inertiajs/react');
const { HttpCancelledError, HttpNetworkError, HttpResponseError } = await import('@inertiajs/core');
const { extendClient } = await import('../dist/http.js');
extendClient();
globalThis.location = new URL('http://app.test/');

const visit = (more) => http.getClient().request({ method: 'get', url: 'http://app.test/page?a=1', data: null, headers: { 'X-Inertia': true }, ...more });

test('what an app adds to a request is sent, once', async () => {
  let runs = 0;
  const remove = http.onRequest((config) => ({ ...config, params: { locale: 'nl', run: ++runs }, headers: { ...config.headers, 'X-Mine': 'yes' } }));
  let sent;
  globalThis.fetch = async (url, { headers, signal }) => (signal.throwIfAborted(), (sent = { url, headers }), new Response('{}'));
  await visit();
  assert.equal(sent.url, 'http://app.test/page?a=1&locale=nl&run=1');
  assert.equal(sent.headers['X-Mine'], 'yes');
  await assert.rejects(visit({ signal: AbortSignal.abort() }));
  assert.equal(runs, 2);
  remove();
});

test("failures are Inertia's own errors, for the visit and for the app", async () => {
  const seen = [];
  const remove = http.onError((error) => void seen.push(error));
  globalThis.fetch = async () => { throw new TypeError('Failed to fetch'); };
  await assert.rejects(visit(), (error) => error instanceof HttpNetworkError && error.code === 'ERR_NETWORK');
  globalThis.fetch = async (_, { signal }) => new Promise((_, reject) => signal.addEventListener('abort', () => reject(signal.reason)));
  const leaving = new AbortController();
  setTimeout(() => leaving.abort());
  await assert.rejects(visit({ signal: leaving.signal }), HttpCancelledError);
  globalThis.fetch = async () => new Response('On fire', { status: 500 });
  await assert.rejects(visit(), (error) => error instanceof HttpResponseError && error.response.data === 'On fire');
  assert.deepEqual(seen.map(({ name }) => name), ['HttpNetworkError', 'HttpCancelledError', 'HttpResponseError']);
  remove();
});

test('some props that come after a change are asked for again, but not forever', async () => {
  const { changedByAction } = await import('../dist/long-list.js');
  const asked = [];
  let meanwhile = [];
  http.setClient({ request: async ({ url }) => (asked.push(url.replace('http://app.test', '')), meanwhile.shift()?.(), { status: 200, data: String(asked.length), headers: {} }) });
  extendClient();
  const go = (address) => void (globalThis.location = new URL(address, 'http://app.test'));
  const some = async (url, ...then) => {
    go('/teams/1');
    asked.length = 0;
    meanwhile = then;
    const { data } = await http.getClient().request({ method: 'get', url: `http://app.test${url}`, headers: { 'X-Inertia': true, 'X-Inertia-Partial-Component': 'Show' } });
    return [data, ...asked];
  };
  assert.deepEqual(await some('/teams/1'), ['1', '/teams/1'], 'nothing has happened');
  assert.deepEqual(await some('/teams/1', changedByAction), ['2', '/teams/1', '/teams/1'], 'an action has changed the page');
  assert.deepEqual(await some('/teams/1', () => go('/teams/1?rows=40')), ['2', '/teams/1', '/teams/1?rows=40'], 'the list has grown');
  assert.deepEqual(await some('/teams/1', () => go('/')), ['1', '/teams/1'], 'the visitor has left');
  assert.deepEqual(await some('/teams/1?only=mine', changedByAction, () => go('/teams/1?rows=40')), ['3', ...Array(3).fill('/teams/1?only=mine')], 'an address of its own stays');
  assert.deepEqual(await some('/teams/1', ...Array(9).fill(changedByAction)), ['3', ...Array(3).fill('/teams/1')], 'actions come faster than answers');
});

test('a page with another one open in it is asked for again', async (t) => {
  const { open } = await import('../dist/slot-state.js');
  const go = (address) => void (globalThis.location = new URL(address, 'http://app.test'));
  const content = (text) => ({ $rsc: text });
  const show = (url, props = {}, more = {}) => (go(url), open.show({ component: 'Show', version: 'v', url, props, ...more }));
  const opened = (url, text) => show(url, { content: content('old'), 'content@dialog': content(text), $slot: { name: 'dialog', behind: '/photos' } }, { encryptHistory: true, sharedProps: ['user'], liveProps: { 'content@dialog': 'own' } });
  const page = (url, text, more) => ({ status: 200, headers: { 'x-inertia': 'true' }, data: JSON.stringify({ component: 'Show', version: 'v', url, props: { content: content(text) }, ...more }) });
  t.after(() => (open.current = open.page = undefined));
  let asked;
  /** What the server answers for the page and for what is open, and what the visitor does meanwhile. */
  const ask = async ({ back = () => page('/photos', 'page'), front = () => page('/photos?id=1', 'photo'), meanwhile = () => {}, only, except }) => {
    asked = [];
    http.setClient({
      request: async ({ url, headers }) => {
        const inSlot = 'X-Rsc-Slot' in headers;
        asked.push(`${inSlot ? 'slot' : 'page'} ${url.replace('http://app.test', '')} ${headers['X-Inertia-Partial-Data'] ?? ''}`.trim());
        const answer = inSlot ? front() : back();
        await null;
        meanwhile();
        return answer;
      },
    });
    extendClient();
    const { data } = await http.getClient().request({ method: 'get', url: location.href, headers: { 'X-Inertia': true, ...(only && { 'X-Inertia-Partial-Component': 'Show', 'X-Inertia-Partial-Data': only }), ...(except && { 'X-Inertia-Partial-Component': 'Show', 'X-Inertia-Partial-Except': except }) } });
    const { url, props, ...rest } = JSON.parse(data);
    return { url, page: props.content?.$rsc, open: props['content@dialog']?.$rsc, slot: props.$slot?.name, ...rest };
  };
  const failing = (status) => () => { throw Object.assign(new Error('failed'), status && { response: { status, headers: {}, data: '' } }); };

  await t.test('both of them', async () => {
    opened('/photos?id=1', 'old');
    const { url, page, open, slot } = await ask({});
    assert.deepEqual([url, page, open, slot, asked.length], ['/photos?id=1', 'page', 'photo', 'dialog', 2]);
  });
  await t.test('only what is open: the entry in the history stays encrypted', async () => {
    opened('/photos?id=1', 'old');
    const { page, open, encryptHistory, sharedProps } = await ask({ only: 'content@dialog' });
    assert.deepEqual([page, open, encryptHistory, sharedProps, asked], [undefined, 'photo', true, ['user'], ['slot /photos?id=1']]);
  });
  await t.test('only the page behind it', async () => {
    opened('/photos?id=1', 'old');
    const answer = await ask({ only: 'content', back: () => page('/photos', 'page') });
    assert.deepEqual([answer.url, answer.page, answer.open, asked], ['/photos?id=1', 'page', undefined, ['page /photos content']]);
  });
  await t.test('a late answer does not replace what was opened after it', async () => {
    for (const only of [undefined, 'content@dialog', 'content,content@dialog']) {
      opened('/photos?id=1', 'old');
      const answer = await ask({ only, meanwhile: () => opened('/photos?id=2', 'second') });
      assert.deepEqual([answer.url, answer.open, answer.slot], ['/photos?id=2', 'second', 'dialog'], only);
    }
    show('/photos', { content: content('old') });
    const answer = await ask({ meanwhile: () => opened('/photos?id=2', 'second') });
    assert.deepEqual([answer.url, answer.page, answer.open], ['/photos?id=2', 'page', 'second'], 'nothing was open yet');
  });
  await t.test('nor does it open again what was closed', async () => {
    for (const only of [undefined, 'content@dialog']) {
      opened('/photos?id=1', 'old');
      const answer = await ask({ only, meanwhile: () => show('/photos', { content: content('old') }) });
      assert.deepEqual([answer.url, answer.open, answer.slot], ['/photos', undefined, undefined], only);
    }
  });
  await t.test('another page, after a redirect, has its own address', async () => {
    opened('/photos?id=1', 'old');
    const answer = await ask({ back: () => page('/login', 'login') });
    assert.deepEqual([answer.url, answer.page, answer.open], ['/login', 'login', undefined]);
  });
  await t.test('also when only some props were asked for: Inertia would leave the rest of the old page', async (t) => {
    const reload = t.mock.method(router, 'reload', () => {});
    opened('/photos?id=1', 'old');
    const answer = await ask({ only: 'content', back: () => page('/login', 'login') });
    assert.deepEqual([answer.url, answer.page], ['/photos?id=1', undefined]);
    await new Promise((resolve) => setTimeout(resolve, 5));
    assert.deepEqual(reload.mock.calls.map(({ arguments: all }) => all), [[]], 'the whole page is asked for');
  });
  await t.test('everything but some props: only the page behind it', async () => {
    opened('/photos?id=1', 'old');
    const answer = await ask({ except: 'other' });
    assert.deepEqual([answer.url, answer.page, answer.open, asked], ['/photos?id=1', 'page', undefined, ['page /photos']]);
  });
  await t.test('an answer between the new address and what React shows waits for that', async () => {
    opened('/photos?id=1', 'old');
    const answer = await ask({ meanwhile: () => (go('/photos?id=2'), setTimeout(() => opened('/photos?id=2', 'second'), 15)) });
    assert.deepEqual([answer.url, answer.open], ['/photos?id=2', 'second']);
  });
  await t.test('it closes when it is gone, and stays when the server fails', async () => {
    for (const [status, left] of [[404, undefined], [403, undefined], [429, 'old'], [500, 'old'], [undefined, 'old']]) {
      opened('/photos?id=1', 'old');
      const answer = await ask({ front: failing(status) });
      assert.deepEqual([answer.url, answer.page, answer.open], [left ? '/photos?id=1' : '/photos', 'page', left], String(status));
      // After a broadcast.
      const reload = t.mock.method(router, 'reload', () => {});
      opened('/photos?id=1', 'old');
      const some = await ask({ front: failing(status), only: 'content@dialog' });
      await new Promise((resolve) => setTimeout(resolve, 5));
      assert.deepEqual([some.url, some.open, reload.mock.callCount()], ['/photos?id=1', left, left ? 0 : 1], `some props, ${status}`);
      reload.mock.restore();
    }
  });
});

test('what was asked for when something opens is asked for again', async (t) => {
  const { unanswered } = await import('../dist/http.js');
  const reload = t.mock.method(router, 'reload', () => {});
  globalThis.location = new URL('http://app.test/photos');
  http.setClient({ request: ({ signal }) => new Promise((_, reject) => signal.addEventListener('abort', () => reject(new Error('cancelled')))) });
  extendClient();
  const opening = async (...all) => {
    const sent = all.map(({ only, path = '/photos', isCancelled = true }) => {
      const leaving = new AbortController();
      const headers = { 'X-Inertia': true, ...(only && { 'X-Inertia-Partial-Component': 'Show', 'X-Inertia-Partial-Data': only }) };
      const request = http.getClient().request({ method: 'get', url: `http://app.test${path}`, headers, signal: leaving.signal });
      return { leaving, request: request.catch(() => {}), isCancelled };
    });
    const askAgain = unanswered();
    for (const { leaving, isCancelled } of sent) if (isCancelled) leaving.abort();
    askAgain();
    sent.forEach(({ leaving }) => leaving.abort());
    await Promise.all(sent.map(({ request }) => request));
    const calls = reload.mock.calls.map(({ arguments: [options] }) => options.only ?? 'all');
    reload.mock.resetCalls();
    return calls;
  };
  t.after(() => reload.mock.restore());
  assert.deepEqual(await opening(), []);
  assert.deepEqual(await opening({ only: 'a,b' }, { only: 'b,c' }), [['a', 'b', 'c']]);
  assert.deepEqual(await opening({ only: 'a' }, {}), ['all'], 'the whole page was asked for');
  assert.deepEqual(await opening({ only: 'a', isCancelled: false }, { path: '/other' }), [], 'an answer still comes, or it was for another page');
});

test('what follows changes is known, also inside another prop', async () => {
  const { livePropsOf } = await import('../dist/slot-state.js');
  const props = { content: { $rsc: 1, url: '/', rows: [] }, slow: { $rsc: 1, url: '/', rows: [], open: 1 }, 'content@dialog': { $rsc: 1, url: '/', rows: [], open: 1 }, stats: { count: 0 }, nothing: null };
  const liveProps = Object.fromEntries(['content', 'slow', 'content@dialog', 'stats.count', 'stats.other', 'nothing.here', 'optional'].map((name) => [name, {}]));
  assert.deepEqual(livePropsOf({ props, liveProps }), ['content', 'content@dialog', 'stats.count']);
  assert.deepEqual(livePropsOf({ props }), []);
});

test('a page is outdated after an action, until it is fetched', async () => {
  const { changedByAction, isFetched, isOutdated } = await import('../dist/long-list.js');
  const now = changedByAction();
  assert.equal(isOutdated('/a'), true);
  isFetched('/a', now);
  assert.equal(isOutdated('/a'), false);
});
