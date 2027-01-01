// Visits on a host that only has files.
import assert from 'node:assert/strict';
import test from 'node:test';

const assigned = [];
globalThis.location = Object.assign(new URL('http://site.test/'), { assign: (url) => assigned.push(url) });
const { fileFor, seenFile, throughFiles } = await import('../dist/files.js');
const visit = (url, more = {}) => ({ method: 'get', url, headers: { 'X-Inertia': true, 'X-Inertia-Version': 'v1', ...more } });
const page = (more = {}) => JSON.stringify({ component: 'Show', props: {}, url: '/films/1', version: 'v1', ...more });
/** Inertia loads this address when the visitor clicks. */
const elsewhere = (url) => ({ status: 409, data: '', headers: { 'x-inertia-location': url } });
const send = (answer) => (config) => throughFiles(config, ({ url }) => url, answer);

test('nothing changes in an app that has a server', async () => {
  seenFile({});
  assert.equal(fileFor(visit('/films/1')), undefined);
  const config = visit('/films/1');
  assert.equal(await send(async (sent) => sent)(config), config);
});

test('each page has a file for visits', () => {
  seenFile({ as_file: true });
  const files = { '/': '/index', '/films/1': '/films/1', '/films/1/': '/films/1', '/films/1.html': '/films/1', '/films?page=2#top': '/films', 'http://site.test/a': '/a' };
  for (const [url, file] of Object.entries(files)) assert.equal(fileFor(visit(url)), `http://site.test${file}.json`, url);
  assert.equal(fileFor(visit('http://elsewhere.test/a')), undefined);
  assert.equal(fileFor({ ...visit('/a'), method: 'post' }), undefined);
  assert.equal(fileFor({ method: 'get', url: '/data' }), undefined, 'a request of the app itself');
});

test('on a host that has the site at a path, its first page has one too', () => {
  seenFile({ as_file: true, files_under: '/project' });
  seenFile({}); // Content inside the page says nothing about it.
  const files = { '/project': '/project/index', '/project/': '/project/index', '/project/index.html': '/project/index', '/project/films/1': '/project/films/1', '/projects': '/projects' };
  for (const [url, file] of Object.entries(files)) assert.equal(fileFor(visit(url)), `http://site.test${file}.json`, url);
  seenFile({ as_file: true, files_under: '/my café' });
  assert.equal(fileFor(visit('/my café')), 'http://site.test/my%20caf%C3%A9/index.json');
  assert.equal(fileFor(visit('/my%20caf%C3%A9/a')), 'http://site.test/my%20caf%C3%A9/a.json');
  seenFile({ as_file: true });
});

test('the file is the answer, at the address that was asked for', async () => {
  const answer = await send(async ({ url }) => ({ status: 200, data: page(), headers: { from: url } }))(visit('/films/1?tab=cast'));
  assert.deepEqual(answer.headers, { from: 'http://site.test/films/1.json', 'x-inertia': 'true' });
  assert.equal(JSON.parse(answer.data).url, '/films/1?tab=cast');
});

test('without a file, or with one of newer scripts, the browser loads the address', async () => {
  const failed = Object.assign(new Error('404'), { response: { status: 404 } });
  const answers = [
    () => Promise.reject(failed),
    async () => ({ status: 200, data: '<h1>Not found</h1>', headers: {} }),
    async () => ({ status: 200, data: '{"url":"/of the host"}', headers: {} }),
    async () => ({ status: 200, data: page({ version: 'v2' }), headers: {} }),
  ];
  for (const [at, answer] of answers.entries()) {
    const settled = await Promise.race([send(answer)(visit(`/a?at=${at}`)).then(() => true), new Promise((done) => setTimeout(done, 20, false))]);
    assert.equal(settled, false);
    assert.deepEqual(await send(answer)(visit('/b', { Purpose: 'prefetch' })), elsewhere('/b'));
  }
  assert.deepEqual(assigned, ['/a?at=0', '/a?at=1', '/a?at=2', '/a?at=3']);
});

test('what should open in a slot opens as a page, because a file has all of it', async () => {
  const slot = { 'X-Rsc-Slot': 'modal' };
  const never = () => assert.fail('it is not asked for');
  void send(never)(visit('/photos/1', slot));
  await new Promise((done) => setTimeout(done, 5));
  assert.equal(assigned.pop(), '/photos/1');
  assert.deepEqual(await send(never)(visit('/photos/1', { ...slot, Purpose: 'prefetch' })), elsewhere('/photos/1'));
});

test('a visit that was cancelled, or has no connection, fails as with a server', async () => {
  const lost = new Error('Network error');
  await assert.rejects(send(() => Promise.reject(lost))(visit('/a')), lost);
  assert.equal(assigned.length, 4);
});
