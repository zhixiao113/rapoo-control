import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import catalog from '../src/cursor-themes.json' with { type: 'json' };
import { createState } from '../src/store.js';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = process.env.CHROME_CDP_URL ? await chromium.connectOverCDP(process.env.CHROME_CDP_URL) : await chromium.launch({ channel: 'chrome', headless: true });
await mkdir('artifacts', { recursive: true });
const results = [], errors = [], requests = [], calls = [];
const preview = '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200"><path d="M110 25v125l28-35 20 42 18-9-20-42h46z" fill="white" stroke="#3a506c" stroke-width="5"/><path d="M280 50v105m-15-105h30m-30 105h30" stroke="#3a506c" stroke-width="6"/></svg>';
try {
  const context = await browser.newContext({ viewport: { width: 1440, height: 1000 } });
  const page = await context.newPage();
  page.on('pageerror', e => errors.push(e.message));
  page.on('request', req => requests.push(req.url()));
  await page.route('https://github.com/**/assets/**', route => route.fulfill({ contentType: 'image/svg+xml', body: preview }));
  await page.route('https://raw.githubusercontent.com/**', route => route.fulfill({ contentType: 'image/svg+xml', body: preview }));
  await page.route('http://asset.localhost/**', route => route.fulfill({ contentType: 'image/svg+xml', body: preview }));
  await context.addInitScript(() => {
    window.__skinListeners = {};
    window.__TAURI__ = { core: { invoke: (command, args) => window.__nativeInvoke(command, args), convertFileSrc: path => 'http://asset.localhost/' + path.split('\\').at(-1) }, event: { listen: async (name, listener) => { window.__skinListeners[name] = listener; return () => {}; } } };
  });
  let pending, failNext = false, downloaded = [], holdStatus = false, releaseStatus;
  let previewDownloads = 0, previewOffline = false; const previewFiles = new Map();
  const ui = createState();
  const state = () => ({ ui, revision: 0, applied_id: ui.activeId, default_keys: ui.profiles[0].keys });
  await page.exposeFunction('__nativeInvoke', async (command, args) => {
    calls.push({ command, args });
    if (command === 'load_state') return state();
    if (command === 'read_snapshot') return { connected: true, battery: 81, message: '测试桥接', revision: 0, actions: ui.profiles[0].keys };
    if (command === 'cursor_skin_preview') {
      if (!previewFiles.has(args.id)) { if (previewOffline) throw Error('offline'); previewDownloads++; previewFiles.set(args.id, 'C:\\cache\\' + args.id + '.svg'); }
      return { path: previewFiles.get(args.id), stamp: '1' };
    }
    if (command === 'cursor_skin_status') { if (holdStatus) { holdStatus = false; await new Promise(resolve => { releaseStatus = resolve; }); } return downloaded; }
    if (command === 'open_cursor_skin_folder' || command === 'open_cursor_skin_link') return;
    if (command === 'enable_cursor_skin') { downloaded = [{ id: args.id, status: 'downloaded', enabled: true }]; return downloaded; }
    if (command === 'disable_cursor_skin') { downloaded = downloaded.map(d => ({ ...d, enabled: false })); return downloaded; }
    if (command === 'import_cursor_skin') return { cancelled: true, records: [] };
    if (command === 'delete_cursor_skin') { downloaded = []; return downloaded; }
    if (command === 'download_cursor_skin') {
      if (failNext) { failNext = false; throw new Error('网络暂不可用'); }
      return new Promise(resolve => { pending = resolve; });
    }
    if (command === 'cancel_cursor_skin') { pending({ id: args.id, status: 'cancelled', received: 0, message: '下载已取消' }); return; }
    throw Error('Unexpected command: ' + command);
  });
  await page.goto(process.env.PREVIEW_URL || 'http://127.0.0.1:4173');
  await page.waitForSelector('[data-native-ready]');
  assert.equal(requests.filter(url => /github\.com/.test(url)).length, 0);
  assert.equal(calls.filter(c => c.command.startsWith('cursor_')).length, 0);
  await page.getByRole('button', { name: '指针皮肤', exact: true }).click();
  await page.locator('.skin-card').last().waitFor();
  assert.equal(await page.locator('.skin-card').count(), catalog.length);
  assert.equal(calls.filter(c => c.command === 'download_cursor_skin').length, 0);
  assert.equal(requests.filter(url => /releases\/download/.test(url)).length, 0);
  const layout = await page.locator('.skins-grid').evaluate(el => getComputedStyle(el).gridTemplateColumns.split(' ').length);
  assert.equal(layout, 3);
  const heights = await page.locator('.skin-card').evaluateAll(cards => cards.map(card => card.getBoundingClientRect().height));
  assert.equal(new Set(heights).size, 1);
  assert.equal(await page.locator('.skin-description').first().evaluate(el => getComputedStyle(el).height), '42px');
  results.push(`${catalog.length} equal-height cards; three columns; fixed two-line descriptions; no package download before click`);
  const main = page.locator('main');
  await main.evaluate(el => { el.scrollTop = 280; });
  const beforeRefreshScroll = await main.evaluate(el => el.scrollTop);
  await page.evaluate(() => window.__skinListeners['cursor-skin-progress']({ payload: { id: 'rose-pine', status: 'error', received: 0, message: 'test' } }));
  assert.equal(await main.evaluate(el => el.scrollTop), beforeRefreshScroll);
  results.push('same-page status refresh preserves the main content scroll position');
  await page.locator('#skin-style').selectOption('像素风');
  assert.equal(await page.locator('.skin-card').count(), 1);
  await page.locator('#skin-style').selectOption('二次元');
  assert.equal(await page.locator('.skin-card').count(), catalog.filter(t => t.tags.includes('二次元')).length);
  await page.locator('#skin-style').selectOption('全部');
  await page.locator('#skin-search').fill('Dawn');
  assert.equal(await page.locator('.skin-card').count(), 1);
  await page.locator('#skin-search').fill('');
  const first = page.locator('[data-skin-id="bibata-ice"]');
  await first.getByRole('button', { name: '项目来源', exact: false }).click();
  assert.equal(calls.filter(c => c.command !== 'cursor_skin_preview').at(-1).command, 'open_cursor_skin_link');
  await first.getByRole('button', { name: '下载皮肤', exact: true }).click();
  await page.waitForFunction(() => document.querySelector('.skin-actions button')?.disabled);
  await page.evaluate(() => window.__skinListeners['cursor-skin-progress']({ payload: { id: 'bibata-ice', status: 'downloading', received: 5138771, message: '' } }));
  assert.equal(await first.locator('progress').getAttribute('value'), '50');
  await first.getByRole('button', { name: '取消', exact: true }).click();
  await first.getByRole('button', { name: '重新下载', exact: true }).waitFor();
  failNext = true;
  await first.getByRole('button', { name: '重新下载', exact: true }).click();
  await first.getByText('网络暂不可用', { exact: false }).waitFor();
  await first.getByRole('button', { name: '重新下载', exact: true }).click();
  pending({ id: 'bibata-ice', status: 'downloaded', received: 10277542, message: '' });
  await first.getByRole('button', { name: '启用', exact: true }).click();
  await first.getByRole('button', { name: '取消启用', exact: true }).waitFor();
  assert.equal(calls.filter(c => c.command !== 'cursor_skin_preview').at(-1).command, 'enable_cursor_skin');
  await first.getByRole('button', { name: '取消启用', exact: true }).click();
  await first.getByRole('button', { name: '启用', exact: true }).waitFor();
  assert.equal(calls.filter(c => c.command !== 'cursor_skin_preview').at(-1).command, 'disable_cursor_skin');
  await first.getByRole('button', { name: '启用', exact: true }).click();
  await first.getByRole('button', { name: '取消启用', exact: true }).waitFor();
  await page.getByRole('button', { name: '软件设置', exact: true }).click();
  assert.equal(await page.locator('.cursor-skins').count(), 0);
  await page.getByRole('button', { name: '指针皮肤', exact: true }).click();
  await page.getByRole('tab', { name: '仓库', exact: true }).click();
  assert.equal(await page.getByRole('tab', { name: '仓库', exact: true }).getAttribute('aria-selected'), 'true');
  assert.equal(await page.locator('.skin-card').count(), 1);
  await page.getByRole('button', { name: '取消启用', exact: true }).waitFor();
  assert.equal(await page.getByRole('button', { name: '导入压缩包', exact: true }).count(), 1);
  assert.equal(await page.getByRole('button', { name: '导入文件夹', exact: true }).count(), 1);
  await page.getByRole('button', { name: '删除', exact: true }).click();
  await page.waitForFunction(() => !document.querySelector('.skin-card'));
  await page.getByRole('button', { name: '指针皮肤', exact: true }).click();
  await page.locator('.skin-card').last().waitFor();
  assert.equal(await page.locator('.skin-card').count(), catalog.length);
  await page.getByRole('tab', { name: '市场', exact: true }).click();
  assert.equal(await page.getByRole('tab', { name: '市场', exact: true }).getAttribute('aria-selected'), 'true');
  holdStatus = true;
  await page.getByRole('tab', { name: '市场', exact: true }).focus();
  await page.getByRole('tab', { name: '市场', exact: true }).press('ArrowRight');
  assert.equal(await page.evaluate(() => document.activeElement.id), 'skin-library-tab');
  await page.getByRole('tab', { name: '仓库', exact: true }).press('ArrowLeft');
  assert.equal(await page.evaluate(() => document.activeElement.id), 'skin-market-tab');
  assert.equal(await page.getByRole('tab', { name: '市场', exact: true }).getAttribute('aria-selected'), 'true');
  releaseStatus();
  await page.waitForFunction(() => getComputedStyle(document.getElementById('skin-market-tab')).borderTopWidth === '0px');
  assert.equal(await page.evaluate(() => getComputedStyle(document.getElementById('skin-market-tab'), '::after').backgroundColor), 'rgb(170, 207, 255)');
  assert.equal(await page.getByText('给指针换一种心情。', { exact: true }).count(), 0);
  await page.waitForFunction(() => document.querySelector('[data-skin-preview="bibata-ice"]')?.naturalWidth > 0);
  const previousDownloads = previewDownloads; previewOffline = true;
  await page.reload(); await page.locator('.skin-card').last().waitFor();
  await page.waitForFunction(() => document.querySelector('[data-skin-preview="bibata-ice"]')?.naturalWidth > 0);
  assert.equal(previewDownloads, previousDownloads);
  assert.equal(requests.filter(url => /^https:\/\/(github\.com|raw\.githubusercontent\.com)/.test(url)).length, 0);
  results.push('market/library borderless tabs and active underline; settings has no library; cached images survive reload offline without remote requests');
  results.push('source link; click to download; 50% progress; cancel; failure/retry; open folder after completion');
  await page.screenshot({ path: 'artifacts/cursor-skins-desktop.png', fullPage: true });
  await page.setViewportSize({ width: 1000, height: 900 });
  assert.equal(await page.locator('.skins-grid').evaluate(el => getComputedStyle(el).gridTemplateColumns.split(' ').length), 2);
  await page.setViewportSize({ width: 390, height: 844 });
  assert.equal(await page.locator('.skins-grid').evaluate(el => getComputedStyle(el).gridTemplateColumns.split(' ').length), 1);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.screenshot({ path: 'artifacts/cursor-skins-mobile.png', fullPage: true });
  const rosePreview = page.locator('[data-skin-preview="rose-pine"]'); if (await rosePreview.count()) await rosePreview.dispatchEvent('error');
  await page.locator('[data-skin-id="rose-pine"] .skin-preview-fallback').waitFor();
  results.push('2/1-column responsive layouts; 390px without overflow; broken image fallback');
  await page.getByRole('button', { name: '按键设置', exact: true }).click();
  assert.equal(await page.locator('main').evaluate(el => el.scrollTop), 0);
  await page.evaluate(() => window.__skinListeners['cursor-skin-progress']({ payload: { id: 'rose-pine', status: 'downloading', received: 100, message: '' } }));
  assert.equal(await page.locator('.mouse-diagram').count(), 1);
  assert.equal(await page.locator('.skin-card').count(), 0);
  assert.equal(calls.filter(c => ['save_state', 'set_profile_preference', 'apply_profile'].includes(c.command)).length, 0);
  assert.deepEqual(errors, []);
  await writeFile('artifacts/cursor-skins-results.json', JSON.stringify({ ok: true, results, errors }, null, 2));
  console.log(results.join('\n'));
} finally { await browser.close(); }
