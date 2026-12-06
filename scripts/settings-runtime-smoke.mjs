import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { createState } from '../src/store.js';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
const base = process.env.PREVIEW_URL || 'http://127.0.0.1:4196';
await mkdir('artifacts', { recursive: true });
const errors = [];
try {
  const page = await browser.newPage({ viewport: { width: 1180, height: 780 } });
  page.on('pageerror', error => errors.push(error.message));
  await page.goto(`${base}/?view=settings`);
  await page.locator('#battery-threshold').selectOption('15');
  await page.reload();
  assert.equal(await page.locator('#battery-threshold').inputValue(), '15');
  await page.getByRole('switch', { name: '低电量提醒', exact: true }).click();
  assert.equal(await page.locator('#battery-threshold').isDisabled(), true);
  await page.reload();
  assert.equal(await page.getByRole('switch', { name: '低电量提醒', exact: true }).getAttribute('aria-checked'), 'false');
  await page.getByRole('switch', { name: '低电量提醒', exact: true }).click();
  await page.locator('#battery-threshold').scrollIntoViewIfNeeded();
  await page.screenshot({ path: 'artifacts/battery-settings-desktop.png' });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: 'artifacts/battery-settings-mobile.png' });
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);

  const native = await browser.newPage({ viewport: { width: 1180, height: 780 } });
  native.on('pageerror', error => errors.push(error.message));
  await native.addInitScript(({ ui }) => {
    // Simulate backend state surviving WebView reconstruction in this isolated tab.
    ui = JSON.parse(sessionStorage.getItem('qa-native-ui') || 'null') || ui;
    let revision = Number(sessionStorage.getItem('qa-native-revision')) || 1;
    let locked = sessionStorage.getItem('qa-native-locked') === 'true';
    const persistFixture = () => {
      sessionStorage.setItem('qa-native-ui', JSON.stringify(ui));
      sessionStorage.setItem('qa-native-revision', String(revision));
      sessionStorage.setItem('qa-native-locked', String(locked));
    };
    const listeners = new Map();
    const view = () => ({ ui, revision, profile_locked: locked, applied_id: ui.activeId, connection: 'radio', battery: 15 });
    window.__emitLock = () => { locked = true; revision++; persistFixture(); listeners.get('state-changed')?.({ payload: view() }); };
    window.__TAURI__ = {
      core: { invoke: async (command, args) => {
        if (command === 'load_state') return view();
        if (command === 'read_snapshot') return { revision, applied_id: ui.activeId, connected: true, connection: 'radio', battery: 15, default_keys: ui.profiles[0].keys, message: '已连接' };
        if (command === 'save_state') { ui = args.ui; revision++; persistFixture(); return view(); }
        throw new Error(`Unexpected native command: ${command}`);
      } },
      event: { listen: async (name, callback) => { listeners.set(name, callback); return () => listeners.delete(name); } },
    };
  }, { ui: createState() });
  await native.goto(`${base}/?view=settings`);
  await native.waitForFunction(() => document.documentElement.hasAttribute('data-native-ready'));
  await native.evaluate(() => window.__emitLock());
  await native.getByText('当前配置已临时锁定', { exact: false }).waitFor();
  await native.locator('#battery-threshold').selectOption('10');
  await native.reload();
  // A rebuilt window receives the runtime lock in load_state, without an event.
  await native.waitForFunction(() => document.documentElement.hasAttribute('data-native-ready'));
  await native.getByText('当前配置已临时锁定', { exact: false }).waitFor();
  assert.equal(await native.locator('#battery-threshold').inputValue(), '10');
  await native.getByText('当前配置已临时锁定', { exact: false }).scrollIntoViewIfNeeded();
  await native.screenshot({ path: 'artifacts/profile-lock-settings-native-mock.png' });
  assert.deepEqual(errors, []);
  await writeFile('artifacts/settings-runtime-smoke.json', JSON.stringify({ passed: true, errors, hardwareWritten: false }, null, 2));
  console.log('settings runtime smoke passed');
} finally { await browser.close(); }
