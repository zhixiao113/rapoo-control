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
  let status = { shortcut: null, registered: false, message: '', revision: 0 }, capture = false, conflict = false;
  const ui = createState(); let revision = 1, locked = false;
  const view = () => ({ ui, revision, profile_locked: locked, applied_id: ui.activeId });
  await page.addInitScript(() => {
    window.__listeners = {};
    window.__TAURI__ = { core: { invoke: (c, a) => window.__invoke(c, a) }, event: { listen: async (name, callback) => { window.__listeners[name] = callback; return () => {}; } } };
  });
  await page.exposeFunction('__invoke', async (command, args) => {
    calls.push({ command, args });
    if (command === 'load_state') return view();
    if (command === 'read_snapshot') return { revision, connected: true, connection: 'radio', battery: 81, message: '', default_keys: ui.profiles[0].keys };
    if (command === 'lock_hotkey_status') return status;
    if (command === 'lock_hotkey_capture') { capture = args.active; return; }
    if (command === 'set_lock_hotkey') {
      assert.equal(args.revision, status.revision);
      if (conflict) throw '该快捷键已被其他应用占用或由系统保留，请更换组合键';
      status = { shortcut: args.shortcut, registered: Boolean(args.shortcut), message: '', revision: status.revision + 1 }; return status;
    }
    throw new Error(`Unexpected ${command}`);
  });
  await page.goto(`${base}/?view=settings`);
  const binding = page.getByRole('button', { name: '设置锁定快捷键' });
  await page.waitForSelector('[data-native-ready]');
  await binding.waitFor();
  await page.waitForFunction(() => !document.querySelector('[data-hotkey-action="edit"]').disabled);
  const dialog = page.locator('.hotkey-dialog');
  const record = async combo => { await binding.click(); await dialog.waitFor(); await page.keyboard.press(combo); };
  const save = () => dialog.getByRole('button', { name: '保存', exact: true }).click();
  await record('Control+Alt+F8'); assert.equal(capture, true);
  await save(); await dialog.waitFor({ state: 'detached' });
  assert.equal(await binding.evaluate(el => document.activeElement === el), true, 'focus returns after a save rerenders the card');
  assert.equal(capture, false); assert.equal(status.shortcut, 'Ctrl+Alt+F8');
  await page.reload(); await page.waitForSelector('[data-native-ready]');
  await page.waitForFunction(() => document.querySelector('[data-hotkey-action="edit"]').textContent === 'Ctrl+Alt+F8');
  await record('Control+Alt+F9'); conflict = true; await save();
  await dialog.getByRole('alert').filter({ hasText: '占用' }).waitFor();
  assert.equal(status.shortcut, 'Ctrl+Alt+F8');
  await dialog.getByRole('button', { name: '取消' }).click();
  await dialog.waitFor({ state: 'detached' }); assert.equal(capture, false); conflict = false;
  await record('a'); assert.equal(await dialog.getByRole('button', { name: '保存', exact: true }).isDisabled(), true);
  await page.keyboard.press('Control+Alt+F10');
  await page.keyboard.press('Shift+A'); assert.equal(await dialog.getByRole('button', { name: '保存', exact: true }).isDisabled(), true);
  await page.keyboard.press('Escape'); await dialog.waitFor({ state: 'detached' });
  assert.equal(status.shortcut, 'Ctrl+Alt+F8');
  locked = true; revision++;
  await page.evaluate(payload => window.__listeners['state-changed']({ payload }), view());
  await page.locator('.hotkey-state').filter({ hasText: '当前配置已锁定' }).waitFor();
  await page.reload(); await page.waitForSelector('[data-native-ready]');
  await page.locator('.hotkey-state').filter({ hasText: '当前配置已锁定' }).waitFor();
  await page.locator('[data-hotkey-action="clear"]').click();
  await page.waitForFunction(() => document.querySelector('[data-hotkey-action="edit"]').textContent === '未设置');
  assert.equal(status.shortcut, null);
  assert.equal(calls.some(c => ['save_state', 'apply_profile', 'set_profile_preference'].includes(c.command)), false);
  for (const width of [1180, 900, 390]) {
    await page.setViewportSize({ width, height: 880 });
    await page.locator('.hotkey-card').scrollIntoViewIfNeeded();
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
    await mkdir('artifacts', { recursive: true });
    await page.screenshot({ path: `artifacts/global-hotkey-${width}.png` });
  }
  assert.deepEqual(errors, []);
  await writeFile('artifacts/global-hotkey-smoke.json', JSON.stringify({ ok: true, errors, realHardwareWritten: false, checks: ['record/save/reload', 'conflict preserves old binding', 'cancel', 'invalid combo clears draft', 'tray state sync/rebuild', 'clear', '1180/900/390 layout'] }, null, 2));
  console.log('Global lock hotkey UI checks passed.');
} finally { await browser.close(); }
