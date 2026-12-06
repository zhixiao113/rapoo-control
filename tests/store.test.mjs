import test from 'node:test';
import assert from 'node:assert/strict';
import { BUTTONS, DEFAULT_KEYS, NORMAL_MOUSE_KEYS, canEditKey, normalizeDefaultProfile, clearDefaultBindings, POLLING_RATES, createState, createProfile, validateState, switchProfile, setProfilePreference, keyDiff, profileForProcess, profileForForeground, normalizeProcess, validAction, connectionPresentation } from '../src/store.js';

test('website title rules take precedence, match longest keyword, and fall back to browser application', () => {
  const state = createState();
  state.profiles[1].processes = ['chrome.exe'];
  state.profiles[1].websites = ['YouTube']; state.profiles[2].websites = ['YouTube Music'];
  const ui = validateState(state);
  assert.equal(profileForForeground(ui, 'CHROME.EXE', 'YouTube Music - 播放列表').id, 'focus');
  assert.equal(profileForForeground(ui, 'chrome.exe', 'YouTube - 视频').id, 'creative');
  assert.equal(profileForForeground(ui, 'chrome.exe', '新建标签页').id, 'creative');
  assert.equal(profileForForeground(ui, 'notepad.exe', 'YouTube').id, 'daily');
  ui.profiles[1].websites = ['😀😀']; ui.profiles[2].websites = ['abc'];
  assert.equal(profileForForeground(ui, 'chrome.exe', 'abc 😀😀').id, 'focus');
  ui.settings.autoSwitch = false;
  assert.equal(profileForForeground(ui, 'chrome.exe', 'YouTube'), null);
});

test('application labels and website rules persist without changing keys or performance; legacy data defaults empty', () => {
  const state = createState(); const p = state.profiles[1];
  p.processes = ['code.exe']; p.applicationNames = { 'code.exe': 'Visual Studio Code', 'unused.exe': 'Discard' }; p.websites = [' 在线文档 '];
  const clean = validateState(JSON.parse(JSON.stringify(state)));
  assert.deepEqual(clean.profiles[1].applicationNames, { 'code.exe': 'Visual Studio Code' });
  assert.deepEqual(clean.profiles[1].websites, ['在线文档']);
  assert.deepEqual(clean.profiles[1].keys, p.keys); assert.equal(clean.profiles[1].dpi, p.dpi);
  state.profiles[0].websites = ['在线文档']; assert.throws(() => validateState(state), /默认配置/);
  delete p.websites; delete p.applicationNames; state.profiles[0].websites = [];
  const legacy = validateState(state).profiles[1]; assert.deepEqual(legacy.websites, []); assert.deepEqual(legacy.applicationNames, {});
  for (const websites of [[' '], ['a'.repeat(81)], ['a\nb'], Array(33).fill('x')]) {
    const ui = createState(); ui.profiles[0].websites = websites; assert.throws(() => validateState(ui));
  }
});

test('default profile protects normal mouse keys and permits only two side buttons', () => {
  const state = createState();
  assert.deepEqual(state.profiles[0].keys, NORMAL_MOUSE_KEYS);
  for (let i = 0; i < 11; i++) {
    assert.equal(canEditKey('daily', i), i === 5 || i === 6);
    assert.equal(canEditKey('creative', i), true);
  }
  state.profiles[0].name = '重命名'; state.profiles[0].keys = Array(11).fill('Q');
  state.profiles[0].keys[3] = 'raw:123:456'; state.profiles[0].keys[6] = 'Z';
  const normalized = normalizeDefaultProfile(state);
  assert.equal(normalized.profiles[0].keys[0], 'left');
  assert.equal(normalized.profiles[0].keys[4], 'dpiCycle');
  assert.equal(normalized.profiles[0].keys[3], 'raw:123:456');
  assert.deepEqual(normalized.profiles[0].keys.slice(5, 7), ['Q', 'Z']);
  assert.deepEqual(normalized.profiles.slice(1), state.profiles.slice(1));
  assert.deepEqual(normalized.profiles[0].keys.slice(7), ['scrollLeft', 'scrollRight', 'scrollUp', 'scrollDown']);
});

test('wheel labels and defaults follow vendor wire slots, not visual order', () => {
  // Side-wheel directions and vertical-wheel directions occupy distinct slots.
  assert.deepEqual(BUTTONS.slice(7), ['横滚轮左', '横滚轮右', '滚轮前滚', '滚轮后滚']);
  assert.deepEqual(DEFAULT_KEYS.slice(7), ['scrollLeft', 'scrollRight', 'scrollUp', 'scrollDown']);
});

test('manual and process switching select each profile performance settings', () => {
  let state = createState();
  for (const [id,dpi,polling,pointerSpeed] of [['daily',2450,500,7],['creative',1600,125,12],['focus',4000,1000,20]]) {
    for (const [field,value] of Object.entries({dpi,polling,pointerSpeed})) state = setProfilePreference(state,id,field,value);
  }
  state.profiles[1].processes=['code.exe'];
  for (const profile of state.profiles) {
    state = switchProfile(state,profile.id);
    assert.deepEqual([state.dpi,state.polling,state.pointerSpeed],[profile.dpi,profile.polling,profile.pointerSpeed]);
  }
  state = switchProfile(state,profileForProcess(state,'Code.EXE').id);
  assert.deepEqual([state.dpi,state.polling,state.pointerSpeed],[1600,125,12]);
  assert.deepEqual(validateState(JSON.parse(JSON.stringify(state))),state);
  assert.deepEqual(createProfile('new','新配置').dpi,3200);
  assert.equal(state.profiles[0].dpi,2450);
});
test('new profiles use immutable defaults even when existing profiles were edited', () => {
  const state = createState(); state.profiles[0].keys[6] = 'F8'; state.profiles[1].keys[0] = 'Q';
  const profile = createProfile('new', '新配置');
  assert.deepEqual(profile.keys, DEFAULT_KEYS); assert.deepEqual(profile.processes, []); assert.equal(profile.image, '');
  profile.keys[6] = 'Q'; assert.equal(DEFAULT_KEYS[6], 'forward');
});
test('v1 stored data migrates without losing names, keys, DPI or polling', () => {
  const old = { version: 1, activeId: 'daily', dpi: 3200, polling: 250, settings: { batteryPill: true, startAtLogin: true }, profiles: [{ id: 'daily', name: '旧配置', keys: ['left', 'middle', 'right', 'F8', 'back', 'back', 'forward', 'Z', 'Q', 'scrollLeft', 'scrollRight'] }] };
  const state = validateState(old);
  assert.equal(state.version, 3); assert.equal(state.profiles[0].name, '旧配置'); assert.deepEqual(state.profiles[0].keys, old.profiles[0].keys);
  assert.equal(state.dpi, 3200); assert.equal(state.pointerSpeed, 10); assert.equal(state.settings.startAtLogin, true);
  assert.equal('batteryPill' in state.settings, false); assert.deepEqual(state.profiles[0].processes, []);
});
test('process ownership is case insensitive and unique across all profiles', () => {
  const state = createState(); state.profiles[2].processes = ['Code.EXE']; state.profiles[1].processes = ['code.exe'];
  assert.throws(() => validateState(state), /游戏配置/);
  state.profiles[1].processes = ['CHROME.EXE'];
  const clean = validateState(state); assert.deepEqual(clean.profiles[2].processes, ['code.exe']);
  assert.equal(profileForProcess(clean, 'Chrome.exe').name, '游戏配置');
  clean.settings.autoSwitch = false; assert.equal(profileForProcess(clean, 'chrome.exe'), null);
});
test('removing a profile releases its binding; unknown foreground returns default', () => {
  const state = createState(); state.profiles[1].processes = ['blender.exe'];
  assert.equal(profileForProcess(state, 'notepad.exe').id, 'daily');
  state.profiles = state.profiles.filter(profile => profile.id !== 'creative');
  state.profiles[1].processes = ['blender.exe']; assert.doesNotThrow(() => validateState(state));
});
test('all four polling options and Windows speed boundaries are accepted', () => {
  for (const polling of POLLING_RATES) for (const pointerSpeed of [1,7,20]) assert.doesNotThrow(() => setProfilePreference(setProfilePreference(createState(),'daily','polling',polling),'daily','pointerSpeed',pointerSpeed));
  for (const pointerSpeed of [0,21,7.5]) assert.throws(() => setProfilePreference(createState(),'daily','pointerSpeed',pointerSpeed));
});
test('single-key and modifier combinations have strict validation', () => {
  for (const action of ['Q', 'F8', 'Ctrl', 'Shift', 'Alt', 'Win', 'combo:Ctrl+Shift+Q', 'combo:Win+ArrowLeft', 'disabled']) assert.ok(validAction(action));
  for (const action of ['__proto__', 'combo:Q', 'combo:Ctrl+Ctrl+Q', 'combo:Root+Q', 'combo:Ctrl+unknown']) assert.equal(validAction(action), false);
});
test('external images, malformed schemas and unsafe process paths are rejected', () => {
  for (const mutate of [
    s => { s.profiles = []; }, s => { s.profiles[1].id = s.profiles[0].id; },
    s => { s.profiles[0].keys[6] = '__proto__'; }, s => { s.profiles[0].dpi = 2451; },
    s => { s.activeId = 'missing'; }, s => { s.profiles[0].image = 'https://example.org/image.png'; },
    s => { s.profiles[0].image = 'data:image/svg+xml;base64,PHN2Zz4='; },
    s => { s.profiles[0].processes = ['C:\\program\\test.exe']; },
    s => { s.profiles[0].processes = ['test.exe', 'TEST.EXE']; },
  ]) { const state = createState(); mutate(state); assert.throws(() => validateState(state)); }
  assert.throws(() => normalizeProcess('"powershell.exe"; calc.exe'));
});
test('a single mapping change produces one diff', () => {
  const before = [...DEFAULT_KEYS]; const after = [...before]; after[6] = 'Q';
  assert.deepEqual(keyDiff(before, after), [{ index: 6, action: 'Q' }]); assert.deepEqual(keyDiff(before, before), []);
});

test('default is the fallback for closed applications and unmatched browser titles, but owns no rules', () => {
  const state = createState(); state.activeId = 'creative'; state.profiles[1].processes = ['game.exe']; state.profiles[2].websites = ['抖音'];
  assert.equal(profileForForeground(state, 'game.exe', '').id, 'creative');
  assert.equal(profileForForeground(state, 'explorer.exe', '').id, 'daily');
  assert.equal(profileForForeground(state, 'chrome.exe', '抖音 - 记录美好生活').id, 'focus');
  assert.equal(profileForForeground(state, 'chrome.exe', '新建标签页').id, 'daily');
  assert.equal(profileForForeground(state, '', ''), null);
  state.settings.autoSwitch = false; assert.equal(profileForForeground(state, 'explorer.exe', ''), null);
  state.profiles[0].processes = ['old.exe']; state.profiles[0].websites = ['旧网站']; state.profiles[0].applicationNames = { 'old.exe': 'Old' }; state.profiles[0].keys[5] = 'Q';
  assert.throws(() => validateState(state), /新建配置/);
  const migrated = validateState(clearDefaultBindings(state));
  assert.deepEqual(migrated.profiles[0].processes, []); assert.deepEqual(migrated.profiles[0].websites, []);
  assert.equal(migrated.profiles[0].keys[5], 'Q'); assert.deepEqual(migrated.profiles[1], state.profiles[1]);
});

test('upgrade restores a missing default even with 24 custom profiles and preserves active selection', () => {
  const old = createState(); old.profiles = Array.from({ length: 24 }, (_, i) => createProfile(`old-${i}`, `Custom ${i}`)); old.activeId = 'old-7';
  old.profiles[7].processes = ['game.exe']; old.profiles[7].keys[6] = 'F8';
  const upgraded = validateState(clearDefaultBindings(old));
  assert.equal(upgraded.profiles.length, 25); assert.equal(upgraded.activeId, 'old-7');
  assert.deepEqual(upgraded.profiles.slice(1), old.profiles);
  assert.equal(profileForForeground(upgraded, 'explorer.exe').id, 'daily');
  assert.throws(() => validateState(old), /不能删除/);
});

test('switch notices default on for old settings and explicit off survives reload', () => {
  const state = createState();
  assert.equal(state.settings.switchNotification, true);
  delete state.settings.switchNotification;
  assert.equal(validateState(state).settings.switchNotification, true);
  state.settings.switchNotification = false;
  const saved = validateState(JSON.parse(JSON.stringify(state)));
  assert.equal(saved.settings.switchNotification, false);
  assert.deepEqual(saved.profiles, state.profiles);
});

test('launcher default mode is opt-in, persists, and leaves games and ordinary apps bound', () => {
  const ui = createState();
  assert.equal(ui.settings.launcherUsesDefault, false);
  delete ui.settings.launcherUsesDefault;
  assert.equal(validateState(ui).settings.launcherUsesDefault, false);
  ui.profiles[1].processes = ['delta_force_launcher.exe', 'steam.exe', 'game.exe', 'notepad.exe'];
  const before = structuredClone(ui.profiles);
  assert.equal(profileForProcess(ui, 'delta_force_launcher.exe').id, 'creative');
  ui.settings.launcherUsesDefault = true;
  const saved = validateState(JSON.parse(JSON.stringify(ui)));
  assert.equal(saved.settings.launcherUsesDefault, true);
  assert.deepEqual(saved.profiles, before);
  for (const process of ['DELTA_FORCE_LAUNCHER.EXE', 'steam.exe']) assert.equal(profileForProcess(saved, process).id, 'daily');
  for (const process of ['game.exe', 'notepad.exe']) assert.equal(profileForProcess(saved, process).id, 'creative');
  saved.settings.autoSwitch = false;
  assert.equal(profileForProcess(saved, 'delta_force_launcher.exe'), null);
});

test('client focus preservation defaults on, migrates old settings, and persists an explicit off', () => {
  const ui = createState(); assert.equal(ui.settings.preserveClientProfile, true);
  delete ui.settings.preserveClientProfile;
  assert.equal(validateState(ui).settings.preserveClientProfile, true);
  ui.settings.preserveClientProfile = false;
  const roundtrip = validateState(JSON.parse(JSON.stringify(ui)));
  assert.equal(roundtrip.settings.preserveClientProfile, false);
  assert.deepEqual(roundtrip.profiles, ui.profiles);
});

test('low battery preferences migrate and validate threshold without touching profiles', () => {
  const ui = createState();
  delete ui.settings.lowBatteryNotification; delete ui.settings.lowBatteryThreshold;
  const migrated = validateState(ui);
  assert.equal(migrated.settings.lowBatteryNotification, true);
  assert.equal(migrated.settings.lowBatteryThreshold, 20);
  migrated.settings.lowBatteryNotification = false; migrated.settings.lowBatteryThreshold = 15;
  const saved = validateState(JSON.parse(JSON.stringify(migrated)));
  assert.equal(saved.settings.lowBatteryNotification, false);
  assert.equal(saved.settings.lowBatteryThreshold, 15);
  assert.deepEqual(saved.profiles, ui.profiles);
  for (const value of [0, 51, 21, 10.5, '20', true]) {
    assert.throws(() => validateState({ ...saved, settings: { ...saved.settings, lowBatteryThreshold: value } }), /阈值/);
  }
});

test('taskbar battery defaults on and persists explicit off without changing sidebar/device preferences', () => {
  const state = createState(); assert.equal(state.settings.taskbarBattery, true);
  delete state.settings.taskbarBattery;
  assert.equal(validateState(state).settings.taskbarBattery, true);
  state.settings.taskbarBattery = false;
  const saved = validateState(JSON.parse(JSON.stringify(state)));
  assert.equal(saved.settings.taskbarBattery, false); assert.deepEqual(saved.profiles, state.profiles);
});

test('connection presentation only displays a confirmed transport, never assumes wired from USB receiver', () => {
  for (const [connection, label] of [['radio','2.4G'],['bluetooth','BT'],['wired','Wired']]) {
    assert.deepEqual(connectionPresentation({connection}), {mode:connection,label});
  }
  for (const snapshot of [null, {connected:true}, {connection:null}, {connection:'unrecognized'}]) assert.deepEqual(connectionPresentation(snapshot), {mode:'none',label:'无线办公鼠标'});
  assert.deepEqual(connectionPresentation(null, false), {mode:'radio',label:'2.4G'});
});
