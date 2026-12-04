import test from 'node:test';
import assert from 'node:assert/strict';
import { createCursorPreviewCache } from '../src/cursor-preview-cache.js';
const tick = () => new Promise(resolve => setImmediate(resolve));
const image = id => ({ dataset: { skinPreview: id }, classList: { remove() {} }, src: '' });
const root = images => ({ querySelectorAll: () => images, querySelector: () => null });

test('native previews use local assets, deduplicate repaint requests, and allow at most two in flight', async () => {
  const requests = [], pending = new Map(), failures = [];
  const themes = ['a', 'b', 'c', 'd'].map(id => ({ id, preview: `https://github.com/${id}` }));
  const images = themes.map(theme => image(theme.id));
  const cache = createCursorPreviewCache({ native: true, failed: id => failures.push(id), convert: p => `http://asset.localhost/${p}`, invoke: (command, args) => {
    requests.push({ command, ...args }); return new Promise((resolve, reject) => pending.set(args.id, { resolve, reject }));
  } });
  cache.mount(root(images), themes); await tick();
  assert.equal(requests.length, 2); assert.equal(cache.source(themes[0]), undefined);
  pending.get('a').resolve({ path: 'a.svg', stamp: '1' }); await tick();
  assert.equal(images[0].src, 'http://asset.localhost/a.svg?v=1');
  assert.equal(requests.length, 3);
  cache.mount(root(images), themes); await tick();
  assert.equal(requests.length, 3, 'repaint must not enqueue another request for cached/in-flight ids');
  cache.leave(); pending.get('b').resolve({ path: 'b.svg', stamp: '1' }); pending.get('c').resolve({ path: 'c.svg', stamp: '1' }); await tick();
  assert.equal(requests.length, 3, 'leaving cancels queued work');
  const reopened = image('a'); cache.mount(root([reopened]), [themes[0]]); await tick();
  assert.equal(requests.length, 3, 'returning reuses a local URL');
  assert.ok(cache.source(themes[0]).startsWith('http://asset.localhost/'));
  cache.retry('a'); cache.mount(root([reopened]), [themes[0]]); await tick();
  assert.equal(requests.at(-1).force, true);
  pending.get('a').reject(Error('offline')); await tick();
  assert.deepEqual(failures, ['a']); cache.leave();
});

test('browser preview keeps normal image URLs and never invokes native network commands', () => {
  const cache = createCursorPreviewCache({ native: false, invoke: () => assert.fail('native IPC'), failed: () => {} });
  const theme = { id: 'a', preview: 'https://github.com/a' };
  assert.equal(cache.source(theme), theme.preview);
  cache.mount(root([image('a')]), [theme]); cache.leave();
});
