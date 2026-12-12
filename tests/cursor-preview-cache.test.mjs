import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile, stat } from 'node:fs/promises';
import { createCursorPreviewCache } from '../src/cursor-preview-cache.js';
const tick = () => new Promise(resolve => setImmediate(resolve));
const image = id => ({ dataset: { skinPreview: id }, classList: { remove() {} }, src: '' });
const root = images => ({ querySelectorAll: () => images, querySelector: () => null });

test('bundled thumbnails match current catalog sources and preserve attribution, with a compact page budget',async()=>{
  const themes=JSON.parse(await readFile(new URL('../src/cursor-themes.json',import.meta.url),'utf8'));
  const thumbnails=JSON.parse(await readFile(new URL('../src/cursor-preview-thumbnails.json',import.meta.url),'utf8'));
  let total=0;const unique=new Set();
  for(const [id,item]of Object.entries(thumbnails)){
    const theme=themes.find(t=>t.id===id);assert.ok(theme);assert.equal(item.preview,theme.preview);assert.equal(item.release,theme.release);assert.equal(item.author,theme.author);assert.equal(item.licenseUrl,theme.licenseUrl);
    const file=new URL('../'+item.src,import.meta.url);const info=await stat(file);assert.equal(info.size,item.bytes);assert.ok(info.size<180000);
    if(!unique.has(item.src)){unique.add(item.src);total+=info.size;}
  }
  assert.deepEqual(themes.filter(theme=>!thumbnails[theme.id]).map(theme=>theme.id),['rose-pine']);assert.ok(total<1400000);
});

test('intersection batches request only visible fallback cards and discard queued offscreen cards',async()=>{
  const oldObserver=globalThis.IntersectionObserver;let handler;
  globalThis.IntersectionObserver=class{constructor(fn){handler=fn;}observe(){}disconnect(){}};
  const calls=[],resolvers=[],themes=['a','b','c','d'].map(id=>({id})),images=themes.map(t=>image(t.id));
  try{
    const cache=createCursorPreviewCache({native:true,convert:p=>p,failed:()=>{},invoke:async(_command,args)=>{calls.push(args.id);return new Promise(resolve=>resolvers.push(resolve));}});
    cache.mount(root(images),themes);await tick();assert.deepEqual(calls,[]);
    handler(images.map(target=>({target,isIntersecting:true})));await tick();assert.deepEqual(calls,['a','b']);
    handler([{target:images[2],isIntersecting:false},{target:images[3],isIntersecting:false}]);
    resolvers.splice(0).forEach(resolve=>resolve({path:'cached.webp'}));await tick();assert.deepEqual(calls,['a','b']);cache.leave();
  }finally{globalThis.IntersectionObserver=oldObserver;}
});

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

test('bundled thumbnails render without native requests and invalidate when the upstream source changes', async () => {
  const theme = { id: 'a', preview: 'https://github.com/a', release: 'v1' };
  const src = './assets/cursor-previews/' + 'a'.repeat(64) + '.webp';
  const calls = [];
  const cache = createCursorPreviewCache({ native: true, failed: () => {}, convert: p => 'asset:'+p, invoke: async (...args) => { calls.push(args); return { path:'new.webp',stamp:'1' }; } });
  cache.setBundled({ a: { src, preview:theme.preview, release:'v1' } });
  assert.equal(cache.renderSource(theme),undefined,'no image src before the card has become visible');
  assert.equal(cache.source(theme),src); cache.mount(root([image('a')]),[theme]); await tick(); assert.equal(calls.length,0);
  assert.equal(cache.renderSource(theme),src);
  assert.equal(cache.source({...theme,release:'v2'}),undefined);
  cache.retry('a'); cache.mount(root([image('a')]),[theme]); await tick();
  assert.equal(calls.length,1); assert.equal(calls[0][1].force,true); assert.match(cache.source(theme),/^asset:/); cache.leave();
});
