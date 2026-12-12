import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { createState } from '../src/store.js';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
const base = process.env.PREVIEW_URL || 'http://127.0.0.1:4196';
const errors = [], calls = [];
try {
  const page = await browser.newPage({ viewport: { width: 1180, height: 880 } });
  page.on('pageerror', error => errors.push(error.message));
  let installed = false;
  await page.addInitScript(ui => {
    window.__TAURI__ = { core: { invoke: (c, a) => window.__invoke(c, a) }, event: { listen: async () => () => {} } };
    window.__ui = ui;
  }, createState());
  await page.exposeFunction('__invoke', async (command, args) => {
    calls.push({ command, args });
    if (command === 'load_state') return { ui: createState(), revision: 1, applied_id: 'daily' };
    if (command === 'read_snapshot') return { revision: 1, connected: true, connection: 'radio', battery: 81, message: '' };
    if (command === 'lock_hotkey_status') return { shortcut: null, registered: false, message: '', revision: 0 };
    const status = { installed, hasInstalled: installed, currentPath: installed ? 'C:\\Users\\测试\\AppData\\Local\\Programs\\Rapoo Control\\RapooControl.exe' : 'E:\\雷柏\\RapooControl.exe', installPath: 'C:\\Users\\测试\\AppData\\Local\\Programs\\Rapoo Control\\RapooControl.exe', webviewVersion: '158.0.0.0' };
    if (command === 'installation_status') return status;
    if (command === 'installation_action') return status;
    throw Error(`Unexpected ${command}`);
  });
  await page.goto(`${base}/?view=settings`);
  const card = page.locator('.installation-card');
  await card.getByText('免安装运行', { exact: true }).waitFor();
  await card.getByRole('button', { name: '获取安装版' }).click();
  await card.getByRole('status').filter({ hasText: '浏览器' }).waitFor();
  assert.equal(calls.filter(c => c.command === 'installation_action' && c.args.action === 'installer').length, 1);
  installed = true; await page.reload();
  await card.getByText('已安装 · 统一入口', { exact: true }).waitFor();
  await card.getByRole('button', { name: '更改安装位置' }).click();
  await card.getByRole('status').filter({ hasText: '可选择安装位置' }).waitFor();
  await card.getByRole('button', { name: '修复启动入口' }).click();
  await card.getByRole('status').filter({ hasText: '已修复' }).waitFor();
  await card.getByRole('button', { name: '打开程序目录' }).click();
  assert.equal(calls.some(c => c.command === 'save_state'), false);
  await mkdir('artifacts', { recursive: true });
  for (const width of [1180, 900, 390]) {
    await page.setViewportSize({ width, height: 880 }); await card.scrollIntoViewIfNeeded();
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
    await page.screenshot({ path: `artifacts/installation-${width}.png` });
  }
  assert.deepEqual(errors, []);
  await writeFile('artifacts/installation-ui-smoke.json', JSON.stringify({ ok: true, errors, productionModified: false, checks: ['standalone download', 'installed paths', 'repair', 'open folder', '1180/900/390 layout'] }, null, 2));
  console.log('Installation UI checks passed.');
} finally { await browser.close(); }
