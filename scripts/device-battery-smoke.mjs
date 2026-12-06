import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { createState, validateState } from '../src/store.js';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
await mkdir('artifacts', { recursive: true });
let ui = createState(), revision = 0;
const baseline = structuredClone(ui.profiles), errors = [];
try {
  const context = await browser.newContext({ viewport: { width: 1180, height: 780 } });
  const page = await context.newPage(); page.on('pageerror', error => errors.push(error.message));
  await context.addInitScript(() => {
    window.__listeners = {};
    window.__TAURI__ = { core: { invoke: (c, a) => window.__nativeInvoke(c, a) }, event: { listen: async (name, callback) => { window.__listeners[name] = callback; return () => {}; } } };
  });
  const view = () => structuredClone({ ui, revision, applied_id: ui.activeId, default_keys: ui.profiles[0].keys });
  await page.exposeFunction('__nativeInvoke', async (command, args) => {
    if (command === 'load_state') return view();
    if (command === 'read_snapshot') return { revision, connection: 'radio', connected: true, battery: 81, message: '模拟 MT760', keys: [], actions: ui.profiles[0].keys };
    if (command === 'save_state') { assert.equal(args.revision, revision); ui = validateState(args.ui); revision++; return view(); }
    throw Error(`Unexpected command ${command}`);
  });
  await page.goto(process.env.PREVIEW_URL || 'http://127.0.0.1:4173');
  await page.waitForSelector('[data-native-ready]');
  await page.getByRole('button', { name: '软件设置', exact: true }).click();
  const noticeToggle = page.getByRole('switch', { name: '配置切换时显示提示', exact: true });
  assert.equal(await noticeToggle.getAttribute('aria-checked'), 'true');
  await noticeToggle.click(); assert.equal(ui.settings.switchNotification, false);
  await page.reload(); assert.equal(await noticeToggle.getAttribute('aria-checked'), 'false');
  await noticeToggle.click(); assert.equal(ui.settings.switchNotification, true);
  const launcherToggle = page.getByRole('switch', { name: '启动器使用默认配置', exact: true });
  assert.equal(await launcherToggle.getAttribute('aria-checked'), 'false');
  await launcherToggle.click(); assert.equal(ui.settings.launcherUsesDefault, true);
  await page.reload(); assert.equal(await launcherToggle.getAttribute('aria-checked'), 'true');
  await launcherToggle.click(); assert.equal(ui.settings.launcherUsesDefault, false);
  const toggle = page.getByRole('switch', { name: '底部导航栏电量显示', exact: true });
  assert.equal(await toggle.getAttribute('aria-checked'), 'true');
  await toggle.click(); assert.equal(ui.settings.taskbarBattery, false);
  await page.reload(); assert.equal(await toggle.getAttribute('aria-checked'), 'false');
  assert.equal(await page.locator('.battery-card b').textContent(), '81%');
  await toggle.click(); assert.equal(ui.settings.taskbarBattery, true);
  const modes = [['radio', '2.4G', 'rgb(224, 74, 74)'], ['bluetooth', 'BT', 'rgb(52, 126, 233)'], ['wired', 'Wired', 'rgb(32, 163, 99)'], [null, '无线办公鼠标', 'rgb(177, 190, 209)']];
  for (const [connection, label, color] of modes) {
    await page.evaluate(({ connection, revision }) => window.__listeners['device-snapshot']({ payload: { revision, connection, connected: connection === 'radio', battery: connection ? 81 : null, message: connection ? '模拟连接' : '未连接' } }), { connection, revision });
    assert.equal(await page.locator('.device small').textContent(), label);
    assert.equal(await page.locator('.device-dot').evaluate(el => getComputedStyle(el).backgroundColor), color);
    if (connection) assert.equal(await page.locator('.device small').evaluate(el => getComputedStyle(el).color), color);
    assert.equal(await page.locator('.battery-track > span').evaluate(el => getComputedStyle(el).backgroundColor), 'rgb(37, 173, 105)');
    await page.screenshot({ path: `artifacts/device-battery-${connection || 'offline'}.png`, fullPage: true });
  }
  assert.deepEqual(ui.profiles, baseline); assert.deepEqual(errors, []);
  await writeFile('artifacts/device-battery-results.json', JSON.stringify({ ok: true, checks: ['taskbar setting defaults on', 'off persists through reload', 'sidebar remains visible', 'green progress bar', 'radio/BT/wired labels and matching dots', 'offline gray and generic label', 'no profile changes'], errors }, null, 2));
  console.log('Device battery settings and connection presentation passed');
} finally { await browser.close(); }
