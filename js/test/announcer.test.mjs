// What is read out after a visit, with a document that this test changes.
import assert from 'node:assert/strict';
import test, { mock } from 'node:test';

const heading = (text, visible = true) => ({ textContent: text, checkVisibility: () => visible });
let h1 = [heading('Photos')];
let host;
const element = () => ({ style: {}, attributes: {}, textContent: '', setAttribute(name, value) { this.attributes[name] = value; }, attachShadow() { return { append: (child) => (this.child = child) }; } });
globalThis.location = new URL('http://app.test/');
globalThis.addEventListener = () => {};
globalThis.document = Object.assign(new EventTarget(), {
  title: 'Photos', cookie: '', createElement: element, querySelectorAll: () => h1, body: { append: (added) => (host = added) },
});
mock.timers.enable({ apis: ['setTimeout'] });
let now = 0;
performance.now = () => now;
const pass = (ms) => { for (let at = 0; at < ms; at += 50) { now += 50; mock.timers.tick(50); } };
const { arrivedAt } = await import('../dist/announcer.js');
const said = () => host.child.textContent;

test('a browser that cannot tell what is visible', () => {
  delete h1[0].checkVisibility;
  h1[0].getClientRects = () => [{}];
  arrivedAt('/');
});

test('nothing for the first page, which the browser reads itself', () => {
  arrivedAt('/');
  pass(2_000);
  assert.equal(said(), '');
  assert.equal(host.child.attributes['aria-live'], 'assertive');
});

test('the title of the next page, also when it comes a little later', () => {
  h1 = [heading('A photo')];
  arrivedAt('/photos/1');
  now += 50; mock.timers.tick(50);
  document.title = 'Dunes';
  pass(50);
  assert.equal(said(), 'Dunes');
});

test('the heading when the title is still that of the page before, but not one that is hidden', () => {
  h1 = [heading('Old, but kept', false), heading(' About ')];
  arrivedAt('/about');
  assert.equal(said(), '');
  pass(100);
  assert.equal(said(), 'About');
});

test('the same name again, and the address when there is no name at all', () => {
  arrivedAt('/about/us');
  pass(1_000);
  assert.equal(said(), 'Dunes');
  document.title = '';
  h1 = [];
  arrivedAt('/nameless');
  pass(1_000);
  assert.equal(said(), '/nameless');
});

test('another query only when the page gets another name, and the last of two visits', () => {
  document.title = 'List';
  arrivedAt('/list');
  pass(200);
  arrivedAt('/list?page=2');
  pass(2_000);
  assert.equal(said(), '');
  arrivedAt('/list?page=2#top');
  document.title = 'One';
  arrivedAt('/one');
  document.title = 'Two';
  arrivedAt('/two');
  pass(1_000);
  assert.equal(said(), 'Two');
});
