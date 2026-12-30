// What the browser checks of the example do not reach. Run with `npm test`.
import assert from 'node:assert/strict';
import test from 'node:test';

const { http, router } = await import('@inertiajs/react');
const { ActionError, serverAction } = await import('../dist/action.js');
const { callServer } = await import('../dist/actions.js');
const { open } = await import('../dist/slot-state.js');
globalThis.document = { cookie: '' }; // After Inertia's client, which expects a real one.
globalThis.location = new URL('http://app.test/page');

const sent = [];
const ours = { 'X-Rsc-Action': '1' };
/** Answers each call with these lines. */
const answers = (...lines) => {
  globalThis.fetch = async (url, { body, headers }) => {
    sent.push({ url, body, headers });
    return new Response(lines.map((line) => `${JSON.stringify(line)}\n`).join(''), { headers: ours });
  };
};

test('an answer that is not from inertia-rsc is an error', async () => {
  globalThis.fetch = async () => new Response('<p>Sign in</p>');
  await assert.rejects(callServer('a', []), ActionError);
  globalThis.fetch = async () => Response.json({ message: 'No', errors: { text: ['Too long'] } }, { status: 422 });
  await assert.rejects(callServer('a', []), { message: 'No', status: 422, errors: { text: ['Too long'] } });
});

test('arguments are sent as JSON, and in a type that Laravel does not read', async () => {
  answers({ result: 1 });
  const date = new Date(0);
  assert.equal(await callServer('app::a [7]', [{ date, gone: undefined }, undefined]), 1);
  const { url, body, headers } = sent.at(-1);
  assert.equal(url, 'http://app.test/page?_rsc_action=app%3A%3Aa');
  assert.deepEqual(JSON.parse(body), [7, { date: '1970-01-01T00:00:00.000Z' }, null]);
  assert.equal(headers['Content-Type'], 'application/x-rsc-action');
});

test('a form is sent with its own fields and files', async () => {
  answers({ result: null });
  const form = new FormData();
  form.append('box', 'a');
  form.append('box', 'b');
  form.append('$ACTION_KEY', 'x');
  form.append('photo', new File(['x'], 'a.png'));
  await callServer('a', [{ errors: null }, form]);
  const { body, headers } = sent.at(-1);
  assert.equal(headers['Content-Type'], undefined, 'fetch writes the boundary');
  assert.deepEqual([...body.keys()], ['$args', 'box', 'box', 'photo']);
  assert.equal(body.get('$args'), '[{"errors":null},{"$form":0}]');
  assert.equal(body.get('photo').name, 'a.png');
  await assert.rejects(callServer('a', [form, new FormData()]), /not two/);
});

test('React can not replace what an action in Node says about itself', async () => {
  await import('../dist/registry.js');
  const save = __webpack_require__('action app::save [1]');
  Object.defineProperties(save, { $$FORM_ACTION: { value: null }, $$IS_SIGNATURE_EQUAL: { value: null }, bind: { value: null } });
  const { data } = save.bind(null, 'x').$$FORM_ACTION();
  assert.deepEqual([...data.values()], ['[1,"x"]']);
});

test('in Node an action tells React how to write a form', () => {
  const { document } = globalThis;
  delete globalThis.document;
  const save = serverAction('app::save');
  globalThis.document = document;
  const plain = save.$$FORM_ACTION();
  assert.deepEqual([plain.action, plain.method, plain.encType, [...plain.data]], ['?_rsc_action=app%3A%3Asave', 'POST', 'multipart/form-data', []]);
  const { action, data } = save.bind(null, 1).bind(null, 'x').$$FORM_ACTION();
  const number = /&_rsc_args=(\d+)$/.exec(action)[1];
  assert.deepEqual([...data], [[`$args:${number}`, '[1,"x"]']]);
  assert.throws(() => save.bind(null, new Map()).$$FORM_ACTION());
});

test('a value that JSON would silently change is refused before anything is sent', async () => {
  answers({ result: 1 });
  const before = sent.length;
  for (const value of [new Map(), new Set(), () => {}, NaN, 1n, 2 ** 53, Symbol('x'), new Blob(['x']), { deep: [new Map()] }, new (class Venue {})()]) {
    await assert.rejects(callServer('a', [value]), /cannot receive this value/);
  }
  assert.equal(sent.length, before);
});

test('calls run one at a time, also after one that failed', async () => {
  const order = [];
  globalThis.fetch = async (url) => {
    const id = url.at(-1);
    order.push(`${id} starts`);
    await new Promise((resolve) => setTimeout(resolve, 10));
    order.push(`${id} ends`);
    return new Response('', { status: 500 });
  };
  await Promise.allSettled([callServer('a', []), callServer('b', [])]);
  assert.deepEqual(order, ['a starts', 'a ends', 'b starts', 'b ends']);
});

test('pages that were fetched before the action are forgotten', async (t) => {
  const flush = t.mock.method(router, 'flushAll', () => {});
  t.mock.method(router, 'reload', () => assert.equal(flush.mock.callCount(), 1));
  answers({ result: 7, page: false });
  assert.equal(await serverAction('a')(1), 7);
  assert.equal(flush.mock.callCount(), 1);
});

test('the page that comes with the answer reaches Inertia without a request', async (t) => {
  t.mock.method(router, 'flushAll', () => {});
  const asked = [];
  const own = { request: async (config) => asked.push(config.url) };
  http.setClient(own);
  const received = [];
  t.mock.method(router, 'reload', ({ headers }) => {
    received.push(http.getClient().request({ url: 'reload', headers }));
    http.getClient().request({ url: 'another visit', headers: {} });
  });
  answers({ result: 7, page: true }, { component: 'Venues' });
  assert.equal(await callServer('a', []), 7);
  const { status, data } = await received[0];
  assert.deepEqual([status, JSON.parse(data), asked], [200, { component: 'Venues' }, ['another visit']]);
  answers({ result: 8 });
  assert.equal(await callServer('a', []), 8);
  assert.equal(received.length, 1, 'an action can leave the page as it is');
});

test('what an action says is shown, also when its page came too late to be used', async (t) => {
  t.mock.method(router, 'on', () => {});
  t.mock.method(router, 'flushAll', () => {});
  const happened = [];
  t.mock.method(router, 'reload', (options) => {
    happened.push(options.headers ? 'its page' : 'asked again');
    options.onCancelToken();
    options.onSuccess({ props: {}, version: null });
    options.onFinish();
  });
  t.mock.method(router, 'flash', (flash) => void happened.push(flash));
  t.after(() => void (globalThis.location = new URL('http://app.test/page')));
  const say = async (flash, search = '?rows=40') => {
    happened.length = 0;
    answers({ result: 1, page: true }, { props: {}, flash });
    const { fetch } = globalThis;
    // A long list grows while the action runs.
    globalThis.fetch = (...args) => ((globalThis.location = new URL(`http://app.test/page${search}`)), fetch(...args));
    globalThis.location = new URL('http://app.test/page');
    assert.equal(await callServer('a', []), 1);
    return [...happened];
  };
  assert.deepEqual(await say({ message: 'Saved' }), ['asked again', { message: 'Saved' }]);
  assert.deepEqual(await say({}), ['asked again']);
  assert.deepEqual(await say(undefined), ['asked again']);
  assert.deepEqual(await say({ message: 'Saved' }, ''), ['its page'], 'Inertia itself shows it');
  // A page is open inside this one: both are asked for.
  open.current = { name: 'dialog', behind: '/page', url: '/page' };
  t.after(() => (open.current = undefined));
  assert.deepEqual(await say({ message: 'Saved' }, ''), ['asked again', { message: 'Saved' }]);
});

test('what an action says follows a visitor who leaves', async (t) => {
  const listeners = new Map();
  t.mock.method(router, 'on', (event, listener) => (listeners.set(listener, event), () => void listeners.delete(listener)));
  t.mock.method(router, 'flushAll', () => {});
  const flash = t.mock.method(router, 'flash', () => {});
  t.mock.method(router, 'reload', (options) => {
    options.onCancelToken();
    options.onCancel(); // The visitor has clicked a link.
    options.onFinish();
  });
  t.after(() => void (globalThis.location = new URL('http://app.test/page')));
  answers({ result: 1, page: true }, { props: {}, flash: { message: 'Saved' } });
  const { fetch } = globalThis;
  globalThis.fetch = (...args) => ((globalThis.location = new URL('http://app.test/page?rows=40')), fetch(...args));
  const happens = async (name, type) => {
    [...listeners].forEach(([listener, event]) => event === name && listener({ detail: { type, page: { url: '/b' } } }));
    await new Promise((resolve) => setTimeout(resolve));
  };
  for (const event of ['navigate', 'success']) {
    globalThis.location = new URL('http://app.test/page');
    await callServer('a', []);
    await happens('success');
    assert.equal(flash.mock.callCount(), 0, 'not on the page that is left');
    globalThis.location = new URL('http://app.test/b');
    await happens('navigate', 'history');
    assert.equal(flash.mock.callCount(), 0, 'that page is asked for again');
    await happens(event);
    assert.deepEqual(flash.mock.calls.map(({ arguments: [said] }) => said), [{ message: 'Saved' }]);
    await happens(event);
    assert.equal(flash.mock.callCount(), 1);
    flash.mock.resetCalls();
  }
});

test('a redirect to another site does not hold up later calls', async (t) => {
  t.mock.method(router, 'flushAll', () => {});
  t.mock.method(router, 'reload', () => {});
  const left = [];
  globalThis.location = Object.assign(new URL('http://app.test/page'), { assign: (url) => left.push(url.href) });
  globalThis.addEventListener = () => {};
  answers({ redirect: 'https://pay.test/' });
  void callServer('a', []);
  await new Promise((resolve) => setTimeout(resolve, 5));
  answers({ result: 2 });
  assert.equal(await callServer('b', []), 2);
  assert.deepEqual(left, ['https://pay.test/']);
});

test('an action ends when the visit that it leads to is stopped, or when the browser has to load the page', { timeout: 5000 }, async (t) => {
  const { isOnScreen } = await import('../dist/on-screen.js');
  isOnScreen({ url: '/page' });
  t.after(() => isOnScreen(undefined));
  t.mock.method(router, 'flushAll', () => {});
  const left = [];
  globalThis.location = Object.assign(new URL('http://app.test/page'), { assign: (url) => left.push(String(url)) });
  globalThis.addEventListener = () => {};
  t.after(() => delete globalThis.addEventListener);
  const visits = (...happens) => t.mock.method(router, 'visit', (_, options) => {
    options.onCancelToken();
    for (const event of happens) options[event]({ props: {}, version: null });
    options.onFinish();
  });
  answers({ redirect: '/next' });
  visits('onBeforeUpdate', 'onCancel');
  assert.equal(await callServer('a', []), undefined);
  assert.deepEqual(left, []);
  visits('onNetworkError');
  // It never answers, because the page is on its way out. The next one does not wait for it.
  void callServer('a', []);
  await new Promise((resolve) => setTimeout(resolve)); // It has been sent.
  answers({ result: 1 });
  assert.equal(await callServer('a', []), 1);
  assert.deepEqual(left, ['http://app.test/next']);
});

test('the browser is made to load a page of which only the hash is new, and a download leaves this one', async (t) => {
  t.mock.method(router, 'flushAll', () => {});
  const left = [];
  globalThis.location = Object.assign(new URL('http://app.test/page'), { assign: (url) => left.push(String(url)), reload: () => left.push('again') });
  globalThis.addEventListener = () => {};
  t.after(() => delete globalThis.addEventListener);
  const visits = (response) => t.mock.method(router, 'visit', (_, options) => {
    options.onCancelToken();
    options.onHttpException(response);
    options.onFinish();
  });
  const sentNow = () => new Promise((resolve) => setTimeout(resolve));
  answers({ redirect: '/page#tasks' });
  visits({ status: 500, headers: {} });
  void callServer('a', []);
  await sentNow();
  assert.deepEqual(left.splice(0), ['http://app.test/page#tasks', 'again']);
  answers({ redirect: '/tasks.csv' });
  for (const response of [{ status: 200, headers: { 'content-disposition': 'attachment; filename=tasks.csv' } }, { status: 204, headers: {} }]) {
    visits(response);
    assert.equal(await Promise.race([callServer('a', []), sentNow().then(sentNow).then(() => 'waits')]), undefined);
    assert.deepEqual(left.splice(0), ['http://app.test/tasks.csv']);
  }
});

test("an error page of the app's own does not load the document", async (t) => {
  t.mock.method(router, 'flushAll', () => {});
  const left = [];
  globalThis.location = Object.assign(new URL('http://app.test/page'), { assign: (url) => left.push(String(url)), reload: () => left.push('again') });
  // As when the app stops Inertia's `httpException` too: nothing else happens.
  const visit = (options) => (options.onCancelToken(), assert.notEqual(options.onHttpException({ status: 403, headers: { 'x-inertia': 'true' } }), false), options.onFinish());
  t.mock.method(router, 'visit', (_, options) => visit(options));
  t.mock.method(router, 'reload', visit);
  answers({ redirect: '/next' });
  await callServer('a', []);
  answers({ result: 1, page: true }, { component: 'Venues' });
  assert.equal(await callServer('a', []), 1);
  assert.deepEqual(left, []);
});

test('a form that stays on screen after a redirect keeps its state', async (t) => {
  t.mock.method(router, 'flushAll', () => {});
  const left = [];
  globalThis.location = Object.assign(new URL('http://app.test/page'), { assign: (url) => left.push(String(url)) });
  const before = { errors: { text: ['Required'] } };
  // As `useActionState` calls it, for an action with one bound argument. The server says which argument is the state.
  const send = () => callServer('a [7]', [before, new FormData()]);
  answers({ redirect: '/next', state: 1 });
  // The app stops it, in a listener of Inertia's `before`.
  const { mock } = t.mock.method(router, 'visit', () => {});
  assert.equal(await send(), before);
  const visits = (happens) =>
    mock.mockImplementation((_, options) => {
      options.onCancelToken();
      happens(options);
      options.onFinish();
    });
  visits((options) => options.onCancel());
  assert.equal(await send(), before, 'the visitor goes elsewhere');
  visits((options) => options.onHttpException({ status: 204, headers: {} }));
  assert.equal(await send(), before, 'a download');
  assert.deepEqual(left, ['http://app.test/next']);
  visits((options) => options.onSuccess({ props: {}, version: null }));
  assert.equal(await send(), before, 'a form in a layout');
  answers({ redirect: '/next' });
  assert.equal(await send(), undefined, 'no argument has the type of the answer');
});

test('a redirect to a script is refused', async () => {
  answers({ redirect: 'javascript:alert(1)' });
  await assert.rejects(callServer('a', []), /cannot redirect/);
});

test('an action of someone who is signed out leads to where the page sends guests', async (t) => {
  t.mock.method(router, 'flushAll', () => {});
  globalThis.fetch = async () => Response.json({ message: 'Unauthenticated.' }, { status: 401 });
  const visits = [];
  let to = '/sign-in';
  t.mock.method(router, 'visit', (url, options) => {
    visits.push(url);
    options.onCancelToken({});
    globalThis.location = new URL(to, 'http://app.test');
    options.onSuccess({ url: to, props: {}, version: null });
    options.onFinish({});
  });
  globalThis.location = new URL('http://app.test/teams/1?page=2');
  assert.equal(await callServer('a', []), undefined);
  assert.deepEqual(visits, ['/teams/1?page=2']);
  // The form can be in a layout that the sign-in page has too.
  const before = { errors: null };
  globalThis.location = new URL('http://app.test/teams/1');
  assert.equal(await callServer('a [7]', [before, new FormData()]), before);
  globalThis.location = new URL('http://app.test/teams/1');
  assert.equal(await callServer('a', [new FormData()]), undefined, 'a form without a state');
  // A page for everyone stays, and its component hears that the action has failed.
  to = '/about';
  globalThis.location = new URL('http://app.test/about');
  await assert.rejects(callServer('a', []), { status: 401, message: 'Unauthenticated.' });
});

test('the HTML of a form has the arguments, and no field that the action does not know', async () => {
  const { createElement } = await import('react');
  const { renderToStaticMarkup } = await import('react-dom/server');
  const { inNode } = await import('../dist/action.js');
  const html = renderToStaticMarkup(createElement('form', { action: inNode('app::save', []).bind(null, 7) }));
  assert.match(html, /<input type="hidden" name="[^"]+:\d+" value="\[7\]"\/>/);
  assert.doesNotMatch(html, /undefined/);
});
