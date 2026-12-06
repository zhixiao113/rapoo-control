import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { createState, validateState, profileForForeground } from '../src/store.js';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
await mkdir('artifacts', { recursive: true });
const errors = [], calls = [];
let ui = createState(), revision = 0;
let holdGame = true, releaseGame;
const baseline = structuredClone(ui);
const catalog = {
  applications: [
    { name: '离线测试应用', executable: 'offline-app.exe', path: 'C:\\Apps\\offline-app.exe', source: 'installed', icon: '' },
    { name: '离线测试应用 第二安装', executable: 'offline-app.exe', path: 'D:\\Other\\offline-app.exe', source: 'installed', icon: '' },
    { name: '三角洲行动', windowTitle: '三角洲行动 · 游戏大厅', executable: 'delta.exe', path: 'E:\\Games\\delta.exe', source: 'installed', running: true, icon: '' },
    { name: '后台服务', executable: 'helper.exe', path: 'C:\\Apps\\helper.exe', source: 'running', running: false, icon: '' },
  ],
  games: [{ name: '未启动的 Steam 游戏', path: 'D:\\SteamLibrary\\steamapps\\common\\Game' }], warnings: [],
};
try {
  const context = await browser.newContext({ viewport: { width: 1180, height: 780 } });
  const page = await context.newPage();
  page.on('pageerror', e => errors.push(e.message));
  await context.addInitScript(() => {
    window.__gameReplies = 0;
    window.__TAURI__ = { core: { invoke: async (c, a) => { const result = await window.__nativeInvoke(c, a); if (c === 'list_game_executables') window.__gameReplies++; return result; } }, event: { listen: async () => () => {} } };
  });
  const view = () => structuredClone({ ui, revision, applied_id: ui.activeId, default_keys: ui.profiles[0].keys });
  await page.exposeFunction('__nativeInvoke', async (command, args) => {
    calls.push(command);
    if (command === 'load_state') return view();
    if (command === 'read_snapshot') return { revision, connected: true, battery: 80, message: '测试桥接', keys: [], actions: ui.profiles[0].keys };
    if (command === 'list_processes') return ['notepad.exe'];
    if (command === 'list_applications') return catalog;
    if (command === 'list_game_executables') {
      assert.equal(args.path, catalog.games[0].path);
      if (holdGame) { holdGame = false; await new Promise(resolve => { releaseGame = resolve; }); return [{ name: 'obsolete', executable: 'obsolete.exe', path: '', source: 'steam', icon: '' }]; }
      return [
        { name: '未启动的 Steam 游戏', executable: 'game-win64-shipping.exe', path: `${args.path}\\Game-Win64-Shipping.exe`, icon: '', source: 'steam', recommended: true },
        { name: '未启动的 Steam 游戏', executable: 'gamelauncher.exe', path: `${args.path}\\GameLauncher.exe`, icon: '', source: 'steam', recommended: false },
      ];
    }
    if (command === 'save_state') { assert.equal(args.revision, revision); ui = validateState(args.ui); revision++; return view(); }
    throw Error(`Unexpected command: ${command}`);
  });
  await page.goto(process.env.PREVIEW_URL || 'http://127.0.0.1:4173');
  await page.waitForSelector('[data-native-ready]');
  await page.getByRole('button', { name: '配置文档', exact: true }).click();
  const editor = page.locator('#editor');
  await page.locator('[data-edit-profile="creative"]').click();
  await editor.getByRole('button', { name: '添加应用', exact: true }).click();
  assert.equal(await page.locator('#process-search').evaluate(e => e === document.activeElement), true);
  await page.locator('#process-search').fill('离线测试');
  const offline = page.locator('[data-process="offline-app.exe"]').first();
  await offline.check();
  await editor.getByRole('tab', { name: '正在运行的应用', exact: true }).click();
  assert.equal(await page.locator('.process-option').count(), 1);
  await page.locator('#process-search').fill('游戏大厅');
  assert.equal(await page.locator('[data-process="delta.exe"]').count(), 1);
  assert.equal(await page.locator('[data-process="helper.exe"]').count(), 0);
  assert.equal(await page.locator('.app-details strong').first().evaluate(e => parseFloat(getComputedStyle(e).fontSize)), 15);
  await editor.getByRole('tab', { name: 'Steam 游戏', exact: true }).click();
  await editor.getByRole('button', { name: /未启动的 Steam 游戏/ }).click();
  await page.getByText('正在读取游戏程序…', { exact: true }).waitFor();
  await editor.getByRole('tab', { name: '应用列表', exact: true }).click();
  await page.locator('#process-search').fill('没有此应用');
  await page.getByText('没有匹配的应用，可手动选择 EXE。', { exact: true }).waitFor();
  await editor.getByRole('tab', { name: 'Steam 游戏', exact: true }).click();
  await editor.getByRole('button', { name: /未启动的 Steam 游戏/ }).click();
  await page.locator('.game-primary-label').waitFor();
  assert.equal(await page.locator('[data-process="game-win64-shipping.exe"]').isVisible(), true);
  assert.equal(await page.locator('[data-process="gamelauncher.exe"]').isVisible(), false, 'helper executables must start collapsed');
  assert.equal(await page.locator('.game-other-programs').getAttribute('open'), null);
  await page.locator('[data-process="game-win64-shipping.exe"]').check();
  releaseGame(); await page.waitForFunction(() => window.__gameReplies === 2);
  assert.equal(await page.locator('[data-process="obsolete.exe"]').count(), 0);
  await page.locator('.game-other-programs summary').click();
  await page.locator('[data-process="gamelauncher.exe"]').check();
  await page.locator('#website-keyword').fill('在线文档');
  await page.locator('#website-keyword').dispatchEvent('compositionstart');
  await page.locator('#website-keyword').dispatchEvent('keydown', { key: 'Enter', code: 'Enter', isComposing: true });
  assert.equal(await page.locator('[data-remove-website]').count(), 0);
  assert.equal(await page.locator('#website-keyword').inputValue(), '在线文档');
  await page.locator('#website-keyword').dispatchEvent('compositionend');
  await page.locator('#website-keyword').fill('YouTube Music');
  await page.locator('#website-keyword').press('Enter');
  await page.screenshot({ path: 'artifacts/application-management.png', fullPage: true });
  await editor.getByRole('button', { name: '保存', exact: true }).click();
  assert.deepEqual(ui.profiles[1].processes, ['offline-app.exe', 'game-win64-shipping.exe', 'gamelauncher.exe']);
  assert.equal(ui.profiles[1].applicationNames['offline-app.exe'], '离线测试应用');
  assert.deepEqual(ui.profiles[1].applicationPaths['offline-app.exe'], ['c:\\apps\\offline-app.exe']);
  assert.equal(profileForForeground(ui, 'offline-app.exe', '', 'C:\\Apps\\offline-app.exe').id, 'creative');
  assert.equal(profileForForeground(ui, 'offline-app.exe', '', 'D:\\Other\\offline-app.exe').id, 'daily');
  assert.ok(ui.profiles[1].applicationNames['game-win64-shipping.exe'].includes('Steam 游戏'));
  assert.equal(profileForForeground(ui, 'msedge.exe', 'YouTube Music - 搜索').id, 'creative');
  assert.deepEqual(ui.profiles.map(p => [p.keys, p.dpi, p.polling, p.pointerSpeed]), baseline.profiles.map(p => [p.keys, p.dpi, p.polling, p.pointerSpeed]));
  await page.locator('[data-edit-profile="focus"]').click();
  await editor.getByRole('button', { name: '添加应用', exact: true }).click();
  await page.locator('#process-search').fill('离线测试');
  assert.ok(await offline.isDisabled());
  assert.equal(await page.locator('[data-process="offline-app.exe"]').nth(1).isDisabled(), false, 'disjoint installation can belong to another profile');
  assert.match(await editor.locator('.app-owner').textContent(), /游戏配置/);
  await page.locator('#website-keyword').fill('YOUTUBE MUSIC');
  await editor.getByRole('button', { name: '添加网站', exact: true }).click();
  assert.match(await page.locator('#toast').textContent(), /已由「游戏配置」/);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: 'artifacts/application-management-mobile.png', fullPage: true });
  assert.ok(await editor.evaluate(e => e.scrollWidth <= e.clientWidth));
  await editor.getByRole('button', { name: '取消', exact: true }).click();
  assert.deepEqual(ui.profiles[2].processes, []);
  assert.deepEqual(ui.profiles[2].websites, []);
  assert.equal(calls.filter(c => c === 'list_applications').length, 1);
  assert.deepEqual(errors, []);
  await writeFile('artifacts/application-management-results.json', JSON.stringify({ ok: true, checks: ['offline application by friendly name', 'Steam game multiple executables without launching', 'large typography', 'application ownership', 'case-insensitive website ownership', 'title matching', 'keys and performance preserved', 'cancel does not mutate saved profile', '390px layout', 'catalog loaded once on demand'], errors }, null, 2));
  console.log('Application management: 10 checks passed');
} finally { await browser.close(); }
