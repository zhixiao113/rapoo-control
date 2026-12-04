// Real Windows / MT760 check. Uses only a child process launched here and restores
// the complete device snapshot and native settings file before leaving.
import assert from 'node:assert/strict';
import { spawn, execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import path from 'node:path';
import { createServer } from 'node:net';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const executable = path.resolve(process.env.NATIVE_EXE || 'src-tauri/target/release/rapoo-control.exe');
const port = await new Promise((resolve, reject) => {
  const server = createServer();
  server.once('error', reject);
  server.listen(0, '127.0.0.1', () => {
    const selected = server.address().port;
    server.close(error => error ? reject(error) : resolve(selected));
  });
});
const endpoint = `http://127.0.0.1:${port}`;
const nativeEnv = { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-debugging-address=127.0.0.1` };
const launch = () => spawn(executable, [], { windowsHide: true, stdio: 'ignore', env: nativeEnv });
const windowCycles = Number(process.env.NATIVE_WINDOW_CYCLES || 5);
assert.ok(Number.isInteger(windowCycles) && windowCycles >= 1 && windowCycles <= 20, 'Window cycles must be 1–20.');
await mkdir('artifacts', { recursive: true });
const child = launch();
let owner = child;
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
let page; let before; let settingsPath; let settingsBytes; let localBackup; let restored = false; let owned = false;
const connections = []; const results = [];
const testIds = ['native-validation-a', 'native-validation-b'];
const memorySamples = {};
const profilePerformance = [{dpi:1600,polling:125,pointerSpeed:7},{dpi:2450,polling:1000,pointerSpeed:12}];
const secondaryChildren = [];
async function memorySample() {
  const script = `$processRows = Get-CimInstance Win32_Process; $treeIds = @(${child.pid}); do { $previousCount = $treeIds.Count; foreach ($row in $processRows) { if ($row.ParentProcessId -in $treeIds -and $row.ProcessId -notin $treeIds) { $treeIds += $row.ProcessId } } } while ($treeIds.Count -ne $previousCount); @(Get-Process -Id $treeIds -ErrorAction SilentlyContinue | Select-Object Id,ProcessName,PrivateMemorySize64,WorkingSet64) | ConvertTo-Json -Compress`;
  const {stdout} = await promisify(execFile)('powershell.exe',['-NoProfile','-Command',script],{windowsHide:true,timeout:10000});
  return JSON.parse(stdout);
}
async function assertOwnedEndpoint() {
  assert.equal(owner.exitCode, null, 'Owned native process exited.');
  const script = `$rows = @(Get-CimInstance Win32_Process); $ownedIds = @(${owner.pid}); do { $previousCount = $ownedIds.Count; foreach ($row in $rows) { if ($row.ParentProcessId -in $ownedIds -and $row.ProcessId -notin $ownedIds) { $ownedIds += $row.ProcessId } } } while ($ownedIds.Count -ne $previousCount); $listeners = @(Get-NetTCPConnection -State Listen -LocalPort ${port} -ErrorAction Stop); if (!$listeners.Count -or @($listeners | Where-Object { $_.OwningProcess -notin $ownedIds }).Count) { throw 'Debug endpoint is not owned by test process' }`;
  await promisify(execFile)('powershell.exe', ['-NoProfile', '-Command', script], { windowsHide: true, timeout: 10000 });
  assert.equal(owner.exitCode, null, 'Owned native process exited during endpoint verification.');
}
async function attach() {
  for (let attempt = 0; attempt < 100; attempt++) {
    try {
      const browser = await chromium.connectOverCDP(endpoint, { timeout: 500 }); connections.push(browser);
      const target = browser.contexts().flatMap(context => context.pages()).find(candidate => /tauri\.localhost|^tauri:/.test(candidate.url()));
      if (target) { await assertOwnedEndpoint(); await target.waitForSelector('#profile-select'); return target; }
    } catch { /* The owned WebView may be starting or being recreated. */ }
    await sleep(200);
  }
  throw new Error('Owned native WebView did not become available.');
}
const call = (command, args) => page.evaluate(({command,args}) => window.__TAURI__.core.invoke(command,args), {command,args});
async function idle() { await page.waitForFunction(() => !document.documentElement.hasAttribute('data-busy')); }
async function saveUi(update) {
  for (let attempt=0;attempt<5;attempt++) {
    const view = await call('load_state'); const ui = structuredClone(view.ui); update(ui);
    try { return await call('save_state',{ui,revision:view.revision}); }
    catch(error) { if (!String(error).includes('后台更新') || attempt===4) throw error; }
  }
}
try {
  page = await attach();
  assert.equal(child.exitCode,null,'Another instance may be running; do not drive an unowned app.'); owned=true;
  await page.waitForFunction(()=>document.documentElement.hasAttribute('data-native-ready'));
  for (let attempt=0;attempt<100;attempt++) { if ((await call('load_state')).ui) break; await sleep(100); }
  let candidate;
  for(let attempt=0;attempt<6;attempt++) {
    candidate=await call('read_snapshot');
    if(candidate.connected && candidate.keys.length===11 && candidate.dpi && candidate.polling && candidate.pointer_speed)break;
    await sleep(300);
  }
  assert.ok(candidate?.connected && candidate.keys.length===11 && candidate.dpi && candidate.polling && candidate.pointer_speed,'MT760 is not ready; no test values have been written.');
  const baselineView = await call('load_state'); assert.ok(baselineView.ui);
  const directory = await page.evaluate(() => window.__TAURI__.path.appDataDir());
  settingsPath = path.join(directory,'settings.json'); settingsBytes = await readFile(settingsPath);
  localBackup = await page.evaluate(()=>localStorage.getItem('rapoo-control:v1'));
  before=candidate;
  await writeFile('artifacts/native-device-before.json',JSON.stringify({view:baselineView,snapshot:before},null,2));
  console.log(`Device: battery ${before.battery}%, ${before.dpi} DPI, ${before.polling} Hz, 11 keys.`);
  await page.getByRole('button',{name:'配置文档',exact:true}).click();
  await page.getByRole('button',{name:'DPI 与性能',exact:true}).click();
  assert.equal(await page.locator('.battery-card b').textContent(),`${before.battery}%`);
  await page.locator('#dpi-range').fill('2450'); await idle();
  assert.equal((await call('read_snapshot')).dpi,2450);
  for (const rate of [125,250,500,1000]) {
    await page.locator(`[data-polling="${rate}"]`).click(); await idle();
    assert.equal((await call('read_snapshot')).polling,rate);
  }
  await page.locator('#pointer-range').fill('7'); await idle();
  assert.equal((await call('read_snapshot')).pointer_speed,7);
  results.push('Actual EXE navigation, battery, DPI slider, four polling register values and Windows pointer speed verified.');
  await call('set_dpi',{dpi:before.dpi}); await call('set_polling',{rate:before.polling}); await call('set_pointer_speed',{value:before.pointer_speed});
  const selfName = path.basename(executable).toLowerCase();
  await saveUi(ui => {
    ui.settings.autoSwitch = false; ui.settings.startAtLogin = baselineView.ui.settings.startAtLogin;
    ui.profiles = ui.profiles.filter(profile=>!testIds.includes(profile.id));
    for (const profile of ui.profiles) profile.processes = profile.processes.filter(name=>name!==selfName);
    for (const [index,id] of testIds.entries()) ui.profiles.push({id,name:`验证 ${index+1}`,image:'',processes:index===1?[selfName]:[],keys:[...before.actions],...profilePerformance[index]});
  });
  await call('apply_profile',{id:testIds[0]});
  // Reload from authoritative disk state before using the actual form.
  await page.reload(); await page.waitForSelector('#profile-select');
  await page.waitForFunction(()=>document.documentElement.hasAttribute('data-native-ready'));
  for(let attempt=0;attempt<50;attempt++) { if(await page.locator('#profile-select').inputValue()===testIds[0]) break; await sleep(100); }
  await page.getByRole('button',{name:'按键设置',exact:true}).click();
  await page.locator('[data-key="5"]').click();
  await page.getByRole('tab',{name:'组合键',exact:true}).click();
  await page.getByRole('button',{name:'自定义按键',exact:true}).click(); await page.keyboard.press('F8');
  await page.getByRole('button',{name:'确定',exact:true}).click();
  await page.waitForFunction(()=>!document.querySelector('#editor').open);
  const changed = await call('read_snapshot');
  assert.deepEqual(changed.keys[5],{func:1,value:65});
  changed.keys.forEach((key,index)=>{if(index!==5)assert.deepEqual(key,before.keys[index]);});
  assert.equal(changed.dpi,profilePerformance[0].dpi); assert.equal(changed.polling,profilePerformance[0].polling);
  results.push('Mouse key 5 set to F8 through actual dialog and read back; other keys unchanged; profile A performance preserved.');
  for (const [modifier, value] of [['Ctrl', 1], ['Shift', 2], ['Alt', 4], ['Win', 8]]) {
    await page.locator('[data-key="5"]').click();
    await page.getByRole('tab', {name:'组合键',exact:true}).click();
    await page.locator(`[name="modifier"][value="${modifier}"]`).locator('..').click();
    await page.getByRole('button',{name:'确定',exact:true}).click();
    await page.waitForFunction(()=>!document.querySelector('#editor').open);
    const snapshot = await call('read_snapshot');
    assert.deepEqual(snapshot.keys[5],{func:2,value});
    snapshot.keys.forEach((actual,index)=>{if(index!==5)assert.deepEqual(actual,before.keys[index]);});
    assert.equal(snapshot.dpi,profilePerformance[0].dpi); assert.equal(snapshot.polling,profilePerformance[0].polling);
  }
  await page.locator('[data-key="5"]').click();
  await page.locator('#disable-key').locator('..').click();
  await page.getByRole('button',{name:'确定',exact:true}).click();
  await page.waitForFunction(()=>!document.querySelector('#editor').open);
  assert.deepEqual((await call('read_snapshot')).keys[5],{func:7,value:0});
  results.push('F8 followed by standalone Ctrl/Shift/Alt/Win excludes the old custom key: hardware value high byte remains zero. Disabled action readback also passes. Physical button output not exercised.');
  for (const [action, func, value] of [
    ['back',3,8], ['forward',3,16], ['scrollUp',11,1], ['scrollDown',11,2],
    ['scrollLeft',12,1], ['scrollRight',12,2], ['computer',4,0x9401], ['dpiCycle',8,3],
    ['closeWindow',2,0x3d04], ['lockPC',2,0x0f08], ['run',2,0x1508],
    ['showDesktop',2,0x0708], ['zoomIn',2,0x5708], ['zoomOut',2,0x5608],
  ]) {
    await page.locator('[data-key="5"]').click();
    await page.getByRole('tab',{name:'基本功能',exact:true}).click();
    await page.locator(`[name="basic-action"][value="${action}"]`).locator('..').click();
    await page.getByRole('button',{name:'确定',exact:true}).click();
    await page.waitForFunction(()=>!document.querySelector('#editor').open);
    const snapshot = await call('read_snapshot');
    assert.deepEqual(snapshot.keys[5],{func,value},action);
    snapshot.keys.forEach((actual,index)=>{if(index!==5)assert.deepEqual(actual,before.keys[index]);});
    assert.equal(snapshot.dpi,profilePerformance[0].dpi); assert.equal(snapshot.polling,profilePerformance[0].polling);
    assert.equal(snapshot.pointer_speed,profilePerformance[0].pointerSpeed);
    console.log(`Basic action ${action}: hardware readback confirmed.`);
  }
  results.push('14 basic actions verified through actual dialog and hardware readback, including corrected navigation/wheel codes; profile A performance preserved. Physical output not exercised.');
  await saveUi(ui=>{ui.profiles.find(profile=>profile.id===testIds[0]).keys=[...before.actions];ui.settings.autoSwitch=true;});
  await call('window_action',{action:'open'});
  for(let attempt=0;attempt<100;attempt++){if((await call('load_state')).ui.activeId===testIds[1])break;await sleep(100);}
  assert.equal((await call('load_state')).ui.activeId,testIds[1]);
  const switched=await call('read_snapshot');
  assert.equal(switched.dpi,profilePerformance[1].dpi); assert.equal(switched.polling,profilePerformance[1].polling); assert.equal(switched.pointer_speed,profilePerformance[1].pointerSpeed);
  assert.equal(await page.locator('#profile-select').inputValue(),testIds[1]);
  results.push('Foreground monitor switches keys plus per-profile DPI, polling and Windows speed; hardware readback matches.');
  await page.screenshot({path:'artifacts/native-exe-settings.png',fullPage:true});
  try { memorySamples.open = await memorySample(); } catch(error) { memorySamples.error = String(error); }
  await saveUi(ui=>{ui.settings.releaseWindow=true;});
  memorySamples.cycles = [];
  for (let cycle = 1; cycle <= windowCycles; cycle++) {
    const closed = page.waitForEvent('close',{timeout:10000});
    void call('window_action',{action:'close'}).catch(()=>{}); await closed;
    assert.equal(child.exitCode,null);
    let closedSample;
    for (let attempt=0;attempt<20;attempt++) {
      await sleep(500); closedSample = await memorySample();
      const rows = Array.isArray(closedSample) ? closedSample : [closedSample];
      if (rows.length === 1 && rows[0].Id === child.pid) break;
    }
    const rows = Array.isArray(closedSample) ? closedSample : [closedSample];
    assert.equal(rows.length,1,'WebView children should exit after settings window destruction.');
    assert.equal(rows[0].Id,child.pid);
    memorySamples.closed = closedSample; memorySamples.cycles.push({cycle,closed:closedSample});
    const second = spawn(executable, [], {windowsHide:true,stdio:'ignore',env:process.env});
    secondaryChildren.push(second);
    const secondExit = await Promise.race([
      new Promise((resolve,reject)=>{second.once('exit',resolve);second.once('error',reject);}),
      sleep(10000).then(()=>{throw new Error('Second instance did not exit.');}),
    ]);
    assert.equal(secondExit,0); assert.equal(child.exitCode,null);
    page = await attach();
    await page.waitForFunction(()=>document.documentElement.hasAttribute('data-native-ready'));
    assert.equal((await call('load_state')).ui.activeId,testIds[1]);
    await page.getByRole('button',{name:'配置文档',exact:true}).click();
    await page.getByRole('button',{name:'按键设置',exact:true}).click();
    console.log(`Window close/reopen ${cycle}/${windowCycles}: ready and clickable, native PID ${child.pid} unchanged.`);
  }
  results.push(`${windowCycles} settings destruction/reopen cycles pass; WebView children exit each time, native PID and saved state preserved, navigation remains clickable.`);
} catch(error) {
  if(page&&!page.isClosed()) {
    const evidence=await page.evaluate(()=>({toast:document.querySelector('#toast')?.textContent,status:document.querySelector('.status-bar')?.textContent,dialog:document.querySelector('#editor')?.innerText})).catch(()=>null);
    await writeFile('artifacts/native-exe-error.json',JSON.stringify({error:String(error),evidence},null,2));
    await page.screenshot({path:'artifacts/native-exe-error.png',fullPage:true}).catch(()=>{});
    console.error('Native error evidence:',evidence);
  }
  throw error;
} finally {
  for (const second of secondaryChildren) if (second.exitCode === null) second.kill();
  if (owned && before && (page?.isClosed() || child.exitCode !== null)) {
    try {
      const opener = launch();
      secondaryChildren.push(opener);
      if (child.exitCode !== null) owner = opener;
      page = await attach();
      await page.waitForFunction(()=>document.documentElement.hasAttribute('data-native-ready'));
    } catch (error) { console.error('Could not reopen owned window for restoration:', error); }
  }
  if (before && page && !page.isClosed()) {
    try {
      await saveUi(ui=>{ui.settings.autoSwitch=false;for(const profile of ui.profiles)if(testIds.includes(profile.id))profile.keys=[...before.actions];});
      await call('set_dpi',{dpi:before.dpi}); await call('set_polling',{rate:before.polling}); await call('set_pointer_speed',{value:before.pointer_speed});
      const after=await call('read_snapshot');
      assert.deepEqual(after.keys,before.keys);assert.deepEqual(after.dpi_table,before.dpi_table);assert.equal(after.polling,before.polling);assert.equal(after.pointer_speed,before.pointer_speed);
      restored=true;await writeFile('artifacts/native-device-after.json',JSON.stringify(after,null,2));
    } catch(error) { console.error('RESTORE FAILED:',error); }
  }
  if(owned&&page&&!page.isClosed()) {
    if(localBackup!==undefined) await page.evaluate(value=>{if(value===null)localStorage.removeItem('rapoo-control:v1');else localStorage.setItem('rapoo-control:v1',value);},localBackup);
    await Promise.race([call('window_action',{action:'quit'}).catch(()=>{}),sleep(1500)]);
  }
  for(let attempt=0;child.exitCode===null&&attempt<30;attempt++)await sleep(100);
  if(child.exitCode===null)child.kill();
  for (const second of secondaryChildren) if (second.exitCode === null) second.kill();
  for (const process of [child, ...secondaryChildren]) {
    if (process.exitCode !== null || process.signalCode !== null) continue;
    await Promise.race([
      new Promise(resolve=>process.once('exit',resolve)),
      sleep(5000).then(()=>{throw new Error(`Test process ${process.pid} did not terminate; baseline settings not overwritten.`);}),
    ]);
  }
  if(settingsPath&&settingsBytes)await writeFile(settingsPath,settingsBytes);
  for(const connection of connections)await connection.close().catch(()=>{});
  await writeFile('artifacts/native-exe-results.json',JSON.stringify({passed:results,deviceRestored:restored,noTestWrites:!before,memory:memorySamples},null,2));
  console.log(results.join('\n'));console.log('Device restored:',restored);
}
assert.ok(restored,'Device must be restored to its exact baseline.');
