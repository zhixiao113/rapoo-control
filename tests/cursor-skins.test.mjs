import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createCursorSkins, SKIN_STYLES, CURSOR_COLLECTIONS } from '../src/cursor-skins.js';
const catalog = JSON.parse(await readFile(new URL('../src/cursor-themes.json', import.meta.url), 'utf8'));
test('sidebar and route expose the cursor skins page', async () => {
  const app = await readFile(new URL('../src/app.js', import.meta.url), 'utf8');
  assert.match(app, /\['skins', 'pointer',/);
  assert.ok(app.includes('skins: cursorSkins.render'));
  assert.match(app, /event.target.id === 'skin-style'.*cursorSkins.filter/);
  assert.ok(!app.includes('settings-skin-library'));
  assert.match(app, /previousScrollTop = renderedView === view/);
  assert.match(app, /nextMain\.scrollTop = previousScrollTop/);
});

test('downloaded library, filters and retry preserve mode; late downloads cannot undo enable or delete', async () => {
  const originalFetch = globalThis.fetch, originalWindow = globalThis.window, originalDocument = globalThis.document;
  let failCatalog = true, listener, resolveDownload, failEnable = false, paints = 0;
  let records = [{ id: 'rose-pine', status: 'downloaded', enabled: true }];
  globalThis.fetch = async () => ({ ok: !failCatalog, json: async () => structuredClone(catalog) });
  globalThis.window = { __TAURI__: { event: { listen: async (_name, callback) => { listener = callback; } } } };
  globalThis.document = { querySelector: () => null };
  const count = skins => (skins.render().match(/class="skin-card"/g) ?? []).length;
  try {
    const skins = createCursorSkins({ native: true, notify: () => {}, repaint: () => paints++, invoke: async (command, args) => {
      if (command === 'cursor_skin_status') return structuredClone(records);
      if (command === 'download_cursor_skin') return new Promise(resolve => { resolveDownload = resolve; });
      if (command === 'enable_cursor_skin') { if (failEnable) throw Error('Cannot apply'); records = [{ id: args.id, status: 'downloaded', enabled: true }]; return structuredClone(records); }
      if (command === 'disable_cursor_skin') { records = records.map(r => ({ ...r, enabled: false })); return structuredClone(records); }
      if (command === 'delete_cursor_skin') { records = []; return []; }
    } });
    skins.observe(); await skins.enter({ library: true });
    failCatalog = false; await skins.action('reload');
    assert.match(skins.render(), /id="skin-library-tab"[^>]*aria-selected="true"/); assert.equal(count(skins), 1);
    assert.ok(skins.render().includes('>取消启用</button>'));
    skins.search('Rose'); skins.filter('动态'); assert.equal(count(skins), 0);
    skins.filter('极简'); assert.equal(count(skins), 1);
    skins.leave(); const before = paints; await skins.enter();
    assert.ok(paints > before); assert.equal(count(skins), catalog.length);
    skins.search('Bibata'); skins.filter('动态'); assert.equal(count(skins), 2);
    skins.search(''); skins.filter('全部');
    const download = skins.action('download', 'bibata-ice');
    listener({ payload: { id: 'bibata-ice', status: 'downloaded', enabled: false } });
    await skins.action('enable', 'bibata-ice');
    resolveDownload({ id: 'bibata-ice', status: 'downloaded', enabled: false }); await download;
    assert.ok(skins.render().includes('>取消启用</button>'));
    failEnable = true; await skins.action('enable', 'rose-pine');
    assert.ok(skins.render().includes('>取消启用</button>'));
    await skins.action('disable', 'rose-pine');
    assert.ok(skins.render().includes('>启用</button>') && !skins.render().includes('>取消启用</button>'));
    failEnable = false; await skins.action('enable', 'rose-pine');
    assert.ok(skins.render().includes('>取消启用</button>'));
    const deleted = skins.action('download', 'bibata-amber');
    listener({ payload: { id: 'bibata-amber', status: 'downloaded', enabled: false } });
    await skins.action('delete', 'bibata-amber');
    resolveDownload({ id: 'bibata-amber', status: 'downloaded', enabled: false }); await deleted;
    await skins.enter({ library: true }); assert.equal(count(skins), 0);
  } finally { globalThis.fetch = originalFetch; globalThis.window = originalWindow; globalThis.document = originalDocument; }
});

test('cursor catalog pins unique Windows archives with attribution and HTTPS previews', () => {
  assert.ok(catalog.length >= 20);
  assert.equal(new Set(catalog.map(t => t.id)).size, catalog.length);
  for (const t of catalog) {
    assert.match(t.id, /^[a-z-]+$/);
    assert.ok(t.url.startsWith(`${t.repository}/releases/download/${t.release}/`));
    assert.ok(t.url.endsWith(t.filename)); assert.match(t.filename, /\.zip$/i);
    assert.ok(t.bytes > 1000 && t.bytes < 64 * 1024 * 1024);
    assert.match(t.preview, /^https:\/\/(github\.com|raw\.githubusercontent\.com)\//);
    assert.ok(t.author && t.description && (t.licenseUrl.startsWith(t.repository) || t.licenseUrl.startsWith('https://creativecommons.org/licenses/')));
    assert.match(t.description, /\p{Script=Han}/u);
    assert.ok(!t.description.includes('??') && !t.name.includes('?'));
    assert.ok(t.tags.length && t.tags.every(tag => SKIN_STYLES.includes(tag)));
  }
  const anime = catalog.find(t => t.id === 'bocchi-ahoge');
  assert.equal(anime.tags[0], '二次元');
  assert.equal(anime.license, 'CC BY-NC-SA 3.0');
  assert.match(anime.url, /Sam-Toki-Mouse-Cursors\/releases\/download\/v10\.01\/STMC\.5\.BTR\.Ahoge\.zip$/);
});

test('cursor page only downloads after action; handles progress/cancel/retry and leaving the page', async () => {
  const originalFetch = globalThis.fetch, originalWindow = globalThis.window, originalDocument = globalThis.document;
  const calls = [], messages = []; let repaint = 0, fetchCount = 0, resolveDownload;
  let listener;
  globalThis.fetch = async () => { fetchCount++; return { ok: true, json: async () => structuredClone(catalog) }; };
  globalThis.window = { __TAURI__: { event: { listen: async (_name, handler) => { listener = handler; } } } };
  globalThis.document = { querySelector: () => null };
  globalThis.CSS ??= { escape: value => value };
  try {
    const skins = createCursorSkins({ native: true, notify: m => messages.push(m), repaint: () => repaint++, invoke: async (command, args) => {
      calls.push({ command, args });
      if (command === 'cursor_skin_status') return [];
      if (command === 'download_cursor_skin') return new Promise(resolve => { resolveDownload = resolve; });
      if (command === 'cancel_cursor_skin') { resolveDownload({ id: args.id, status: 'cancelled', received: 0 }); }
      if (command === 'enable_cursor_skin') return [{ id: args.id, status: 'downloaded', enabled: true }];
      if (command === 'disable_cursor_skin') return [{ id: args.id, status: 'downloaded', enabled: false }];
      if (command === 'import_cursor_skin') return { cancelled: true, records: [] };
      if (command === 'delete_cursor_skin') return [];
    } });
    assert.equal(fetchCount, 0); skins.observe(); await skins.enter();
    assert.equal(fetchCount, 2); assert.equal(calls.some(c => c.command === 'download_cursor_skin'), false);
    assert.equal((skins.render().match(/class="skin-card"/g) ?? []).length, catalog.length);
    skins.filter('像素风'); assert.equal((skins.render().match(/class="skin-card"/g) ?? []).length, 1);
    skins.filter('二次元'); assert.equal((skins.render().match(/class="skin-card"/g) ?? []).length, 5);
    skins.filter('全部');
    skins.search('Dawn'); assert.equal((skins.render().match(/class="skin-card"/g) ?? []).length, 1); skins.search('');
    const attempt = skins.action('download', 'bibata-ice');
    assert.ok(skins.render().includes('下载中 0%'));
    listener({ payload: { id: 'bibata-ice', status: 'downloading', received: 5138771 } });
    assert.ok(skins.render().includes('下载中 50%'));
    await skins.action('cancel', 'bibata-ice'); await attempt;
    assert.ok(skins.render().includes('重新下载'));
    const retry = skins.action('download', 'bibata-ice'); resolveDownload({ id: 'bibata-ice', status: 'downloaded' }); await retry;
    assert.ok(skins.render().includes('>删除</button>') && skins.render().includes('>启用</button>'));
    listener({payload:{id:'bibata-ice',status:'downloaded',received:10277542}});
    await skins.action('enable', 'bibata-ice'); assert.equal(calls.at(-1).command, 'enable_cursor_skin');
    assert.ok(skins.render().includes('>取消启用</button>'));
    await skins.action('disable', 'bibata-ice'); assert.equal(calls.at(-1).command, 'disable_cursor_skin');
    assert.ok(skins.render().includes('>启用</button>') && !skins.render().includes('>取消启用</button>'));
    await skins.action('enable', 'bibata-ice'); assert.equal(calls.at(-1).command, 'enable_cursor_skin');
    await skins.action('delete', 'bibata-ice'); assert.equal(calls.at(-1).command, 'delete_cursor_skin');
    assert.ok(!skins.render().includes('>取消启用</button>'));
    await skins.enter({library:true}); assert.match(skins.render(), /id="skin-library-tab"[^>]*aria-selected="true"/);
    assert.equal((skins.render().match(/class="skin-card"/g) ?? []).length,0);
    await skins.enter();
    skins.previewFailed('rose-pine'); assert.ok(skins.render().includes('预览暂不可用'));
    const oldAttempt = skins.action('download', 'bibata-amber'); const oldResolve = resolveDownload;
    listener({ payload: { id: 'bibata-amber', status: 'cancelled', received: 0 } });
    const newAttempt = skins.action('download', 'bibata-amber'); const newResolve = resolveDownload;
    oldResolve({ id: 'bibata-amber', status: 'cancelled', received: 0 }); await oldAttempt;
    assert.ok(skins.render().includes('下载中 0%'));
    newResolve({ id: 'bibata-amber', status: 'downloaded', received: 11979435 }); await newAttempt;
    skins.leave(); const previous = repaint; listener({ payload: { id: 'bibata-amber', status: 'error', message: '<img src=x onerror=alert(1)>' } });
    assert.equal(repaint, previous); assert.ok(!skins.render().includes('<img src=x'));
    assert.ok(skins.render().includes('下载目录'));
    assert.equal(calls.some(c => ['save_state', 'apply_profile', 'set_profile_preference'].includes(c.command)), false);
    assert.deepEqual(messages, ['指针皮肤已启用。', '已取消启用，恢复原指针方案。', '指针皮肤已启用。', '皮肤已删除。']);
    assert.equal(CURSOR_COLLECTIONS.length,2);
  } finally { globalThis.fetch = originalFetch; globalThis.window = originalWindow; globalThis.document = originalDocument; }
});

test('library import flow shows local skins with cancel-restore button', async () => {
  const originalFetch = globalThis.fetch, originalWindow = globalThis.window, originalDocument = globalThis.document;
  const messages = [], calls = [];
  let records = [];
  globalThis.fetch = async () => ({ ok: true, json: async () => structuredClone(catalog) });
  globalThis.window = { __TAURI__: { event: { listen: async () => {} } } };
  globalThis.document = { querySelector: () => null };
  try {
    const skins = createCursorSkins({ native: true, notify: m => messages.push(m), repaint: () => {}, invoke: async (command, args) => {
      calls.push({ command, args });
      if (command === 'cursor_skin_status') return structuredClone(records);
      if (command === 'import_cursor_skin') {
        if (args.mode === 'folder') return { cancelled: true, records: [] };
        records = [{ id: 'local-demo-ab12cd34', status: 'downloaded', enabled: false, imported: true, name: '演示皮肤', received: 2048 }];
        return { cancelled: false, records: structuredClone(records) };
      }
      if (command === 'enable_cursor_skin') { records = records.map(r => ({ ...r, enabled: r.id === args.id })); return structuredClone(records); }
      if (command === 'disable_cursor_skin') { records = records.map(r => ({ ...r, enabled: false })); return structuredClone(records); }
    } });
    skins.observe(); await skins.enter({ library: true });
    assert.ok(skins.render().includes('导入压缩包') && skins.render().includes('导入文件夹'));
    assert.ok(skins.render().includes('暂无匹配的已下载皮肤'));
    await skins.action('import-folder');
    assert.equal(messages.at(-1), '已取消导入。');
    await skins.action('import');
    assert.equal(calls.at(-1).args.mode, 'file');
    assert.ok(skins.render().includes('演示皮肤'));
    assert.ok(skins.render().includes('本地导入 · 无预览') && skins.render().includes('已导入 · 本地文件'));
    assert.ok(skins.render().includes('>启用</button>'));
    await skins.action('enable', 'local-demo-ab12cd34');
    assert.equal(calls.at(-1).command, 'enable_cursor_skin');
    assert.ok(skins.render().includes('>取消启用</button>'));
    await skins.action('disable', 'local-demo-ab12cd34');
    assert.equal(calls.at(-1).command, 'disable_cursor_skin');
    assert.ok(skins.render().includes('>启用</button>') && !skins.render().includes('>取消启用</button>'));
    assert.deepEqual(messages, ['已取消导入。', '皮肤已导入，可在仓库中启用。', '指针皮肤已启用。', '已取消启用，恢复原指针方案。']);
  } finally { globalThis.fetch = originalFetch; globalThis.window = originalWindow; globalThis.document = originalDocument; }
});
