import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { createState, validateState } from '../src/store.js';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
const base = process.env.PREVIEW_URL || 'http://127.0.0.1:4173';
await mkdir('artifacts', { recursive: true });
const results = [], errors = [];
try {
  const context = await browser.newContext({ viewport: { width: 1180, height: 780 } });
  const page = await context.newPage();
  page.on('pageerror', error => errors.push(error.message));
  let ui = createState(), revision = 0, releaseCatalog, releasePicker, pickerCalls = 0;
  ui.profiles[2].processes = ['reserved.exe'];
  const baseline = structuredClone(ui);
  const catalogGate = new Promise(resolve => { releaseCatalog = resolve; });
  const view = () => structuredClone({ ui, revision, applied_id: ui.activeId, default_keys: ui.profiles[0].keys });
  await context.addInitScript(() => {
    window.__pickerReplies = 0; window.__bindingListeners = {};
    window.__TAURI__ = { core: { invoke: async (c, a) => { const result = await window.__nativeInvoke(c, a); if (c === 'choose_program_files') window.__pickerReplies++; return result; } }, event: { listen: async (name, handler) => { window.__bindingListeners[name] = handler; return () => {}; } } };
  });
  await page.exposeFunction('__nativeInvoke', async (command, args) => {
    if (command === 'load_state') return view();
    if (command === 'read_snapshot') return { revision, connected: true, battery: 80, message: '测试桥接', keys: [], actions: ui.profiles[0].keys };
    if (command === 'list_processes') return ['notepad.exe'];
    if (command === 'choose_program_files') { pickerCalls++; return new Promise(resolve => { releasePicker = resolve; }); }
    if (command === 'list_applications') { await catalogGate; return { applications: [{ name: '目录加载完成', executable: 'catalog-app.exe', source: 'installed', path: '', icon: '' }], games: [], warnings: [] }; }
    if (command === 'save_state') { assert.equal(args.revision, revision); ui = validateState(args.ui); revision++; return view(); }
    throw Error(`Unexpected command ${command}`);
  });
  await page.goto(base); await page.waitForSelector('[data-native-ready]');
  await page.getByRole('button', { name: '配置文档', exact: true }).click();
  const editor = page.locator('#editor');
  await page.locator('[data-edit-profile="creative"]').click();
  await editor.getByRole('button', { name: '添加应用', exact: true }).click();
  const file = name => ({ name: name.replace(/\.exe$/i, ''), executable: name, path: `C:\\Manual\\${name}`, source: 'manual' });
  const complete = async entries => { const expected = pickerCalls; releasePicker(entries); await page.waitForFunction(count => window.__pickerReplies === count, expected); };
  await editor.getByRole('button', { name: '手动选择 EXE', exact: true }).click();
  await assertEventually(() => pickerCalls === 1);
  releaseCatalog();
  await page.locator('[data-process="catalog-app.exe"]').waitFor();
  await complete([file('Manual-App.exe')]);
  const selected = editor.locator('[data-remove-process="manual-app.exe"]');
  await selected.waitFor({ timeout: 3000 });
  results.push('manual EXE remains selected when catalog finishes while chooser is open');
  await editor.getByRole('button', { name: '完成', exact: true }).click();
  assert.equal(await selected.count(), 1);
  await page.screenshot({ path: 'artifacts/program-selection-fixed.png', fullPage: true });
  await editor.getByRole('button', { name: '保存', exact: true }).click();
  assert.deepEqual(ui.profiles[1].processes, ['manual-app.exe']);
  assert.deepEqual(ui.profiles[1].applicationPaths, { 'manual-app.exe': ['c:\\manual\\manual-app.exe'] });
  await page.locator('[data-edit-profile="creative"]').click();
  assert.equal(await selected.count(), 1);
  assert.deepEqual(ui.profiles.map(p => [p.keys, p.dpi, p.polling, p.pointerSpeed]), baseline.profiles.map(p => [p.keys, p.dpi, p.polling, p.pointerSpeed]));
  results.push('selected app appears immediately, after finish, and after save/reopen without changing keys or performance');
  const pick = async () => {
    const previous = pickerCalls;
    await editor.getByRole('button', { name: '手动选择 EXE', exact: true }).click();
    await assertEventually(() => pickerCalls === previous + 1);
  };
  await editor.getByRole('button', { name: '添加应用', exact: true }).click();
  await pick(); await complete([file('Manual-App.exe'), file('Second-App.exe'), file('RESERVED.EXE')]);
  assert.equal(await selected.count(), 1);
  assert.equal(await editor.locator('[data-remove-process="second-app.exe"]').count(), 1);
  assert.equal(await editor.locator('[data-remove-process="reserved.exe"]').count(), 0);
  assert.match(await page.locator('#toast').textContent(), /已由「专注模式」/);
  results.push('manual multi-select deduplicates applications and rejects another profile owner');
  await selected.click();
  await pick(); await complete([file('Manual-App.exe')]);
  assert.equal(await selected.count(), 1);
  results.push('a removed EXE can be selected again');
  await pick(); await complete([]);
  assert.equal(await page.locator('#process-files').count(), 0);
  assert.equal(await selected.count(), 1);
  await pick();
  await editor.getByRole('button', { name: '取消', exact: true }).click();
  await page.locator('[data-edit-profile="focus"]').click();
  await complete([file('Wrong-Profile.exe')]);
  assert.equal(await editor.locator('[data-remove-process="wrong-profile.exe"]').count(), 0);
  assert.equal(await page.locator('#process-files').count(), 0);
  assert.deepEqual(ui.profiles[1].processes, ['manual-app.exe']);
  assert.deepEqual(ui.profiles[2].processes, ['reserved.exe']);
  results.push('cancel cleans up file input and late picker result cannot modify a different draft');
  await editor.getByRole('button', { name: '取消', exact: true }).click();
  await page.getByRole('button', { name: '软件设置', exact: true }).click();
  await page.evaluate(() => window.__bindingListeners['binding-status']({ payload: { sequence: 2, application: 'Manual App', path: 'c:\\manual\\manual-app.exe', profileName: '游戏配置', rule: '程序路径', phase: 'active' } }));
  assert.match(await page.locator('.binding-overview').textContent(), /已生效/);
  assert.match(await page.locator('.binding-overview').textContent(), /Manual App/);
  await page.evaluate(() => window.__bindingListeners['binding-status']({ payload: { sequence: 1, application: 'Obsolete App', profileName: '专注模式', rule: '程序名称', phase: 'pending' } }));
  assert.doesNotMatch(await page.locator('.binding-overview').textContent(), /Obsolete App/);
  await page.screenshot({ path: 'artifacts/application-binding-status.png', fullPage: true });
  results.push('binding status updates without changing saved profiles');
  assert.deepEqual(errors, []);
  console.log(results.join('\n'));
  await writeFile('artifacts/program-selection-results.json', JSON.stringify({ ok: true, results, errors }, null, 2));
} catch (error) {
  await writeFile('artifacts/program-selection-results.json', JSON.stringify({ ok: false, results, errors, failure: error.message }, null, 2));
  throw error;
} finally { await browser.close(); }

async function assertEventually(predicate) {
  for (let i = 0; i < 50; i++) { if (predicate()) return; await new Promise(resolve => setTimeout(resolve, 20)); }
  assert.ok(predicate(), 'native picker command was not received');
}
