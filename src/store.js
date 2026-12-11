import { normalizeProcess, normalizeApplicationPath, applicationOwner, isLauncher } from './application-bindings.js';
export { normalizeProcess } from './application-bindings.js';
export const STORAGE_KEY = 'rapoo-control:v1';
export const DPI_LEVELS = [800, 1000, 1200, 1600, 2400, 3200, 4000];
export const POLLING_RATES = [125, 250, 500, 1000];
export const BUTTONS = ['左键', '中键', '右键', '保留槽位', 'DPI 切换键', '侧键 1', '侧键 2', '横滚轮左', '横滚轮右', '滚轮前滚', '滚轮后滚'];
// Physical positions and wire encodings still need device verification.
export const ACTIONS = {
  left: { label: '左键', group: '基本功能' }, middle: { label: '中键', group: '基本功能' }, right: { label: '右键', group: '基本功能' },
  back: { label: '后退', group: '基本功能' }, forward: { label: '前进', group: '基本功能' },
  scrollUp: { label: '滚轮前滚', group: '基本功能' }, scrollDown: { label: '滚轮后滚', group: '基本功能' },
  scrollLeft: { label: '滚轮左滚', group: '基本功能' }, scrollRight: { label: '滚轮右滚', group: '基本功能' },
  computer: { label: '我的电脑', group: '基本功能' }, win: { label: 'Win', group: '基本功能' },
  dpiCycle: { label: 'DPI 切换', group: '基本功能' }, closeWindow: { label: '关闭窗口', group: '基本功能' },
  lockPC: { label: '锁定电脑', group: '基本功能' }, run: { label: '运行', group: '基本功能' },
  showDesktop: { label: '显示桌面', group: '基本功能' }, zoomIn: { label: '放大屏幕', group: '基本功能' },
  zoomOut: { label: '缩小屏幕', group: '基本功能' }, disabled: { label: '禁用按键', group: '基本功能' },
};
export const SINGLE_KEYS = [...'ABCDEFGHIJKLMNOPQRSTUVWXYZ', ...'0123456789', ...Array.from({ length: 12 }, (_, i) => `F${i + 1}`), 'Escape', 'Enter', 'Space', 'Tab', 'Backspace', 'Delete', 'Home', 'End', 'PageUp', 'PageDown', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'];
export const MODIFIER_KEYS = ['Ctrl', 'Shift', 'Alt', 'Win'];
for (const key of MODIFIER_KEYS) ACTIONS[key] = { label: key, group: '修饰键' };
for (const key of SINGLE_KEYS) ACTIONS[key] = { label: key === 'Escape' ? 'Esc' : key, group: '自定义按键' };
export const DEFAULT_KEYS = Object.freeze(['left', 'middle', 'right', '7', 'dpiCycle', 'back', 'forward', 'scrollLeft', 'scrollRight', 'scrollUp', 'scrollDown']);
export const DEFAULT_PROFILE_ID = 'daily';
export const DEFAULT_BINDING_MESSAGE = '默认配置不能绑定应用或网站，请新建配置后绑定。';
export function clearDefaultBindings(state) {
  const profiles = state.profiles.map(profile => profile.id === DEFAULT_PROFILE_ID ? { ...profile, processes: [], websites: [], applicationNames: {}, applicationPaths: {} } : profile);
  if (!profiles.some(profile => profile.id === DEFAULT_PROFILE_ID)) profiles.unshift(createProfile(DEFAULT_PROFILE_ID, '默认配置'));
  return { ...state, profiles };
}
export const NORMAL_MOUSE_KEYS = DEFAULT_KEYS;
export function canEditKey(profileId, index) { return profileId !== DEFAULT_PROFILE_ID || index === 5 || index === 6; }
export function normalizeDefaultProfile(state) {
  return { ...state, profiles: state.profiles.map(profile => profile.id !== DEFAULT_PROFILE_ID ? profile : { ...profile, keys: profile.keys.map((key, index) => index === 3 || canEditKey(profile.id, index) ? key : NORMAL_MOUSE_KEYS[index]) }) };
}
export const COMMON_PROCESSES = ['chrome.exe', 'msedge.exe', 'Code.exe', 'Photoshop.exe', 'Illustrator.exe', 'blender.exe', 'WeChat.exe', 'explorer.exe', 'obs64.exe', 'notepad.exe'];
export function actionLabel(action) {
  if (action.startsWith('raw:')) return '原有功能';
  return ACTIONS[action]?.label || (action.startsWith('combo:') ? action.slice(6).replaceAll('+', ' + ') : '未设置');
}
export function validAction(action) {
  if (typeof action !== 'string') return false;
  if (Object.hasOwn(ACTIONS, action)) return true;
  if (/^raw:\d{1,5}:\d{1,5}$/.test(action)) return action.slice(4).split(':').every(value => Number(value) <= 65535);
  if (!action.startsWith('combo:')) return false;
  const parts = action.slice(6).split('+'); const key = parts.pop();
  return SINGLE_KEYS.includes(key) && parts.length >= 1 && parts.length <= 4 && new Set(parts).size === parts.length && parts.every(mod => ['Ctrl', 'Shift', 'Alt', 'Win'].includes(mod));
}
export const DEFAULT_PERFORMANCE = Object.freeze({ dpi: 3200, polling: 250, pointerSpeed: 10 });
export function createProfile(id, name) { return { id, name, image: '', processes: [], applicationNames: {}, applicationPaths: {}, websites: [], keys: [...DEFAULT_KEYS], ...DEFAULT_PERFORMANCE }; }
export function normalizeWebsite(value) {
  if (typeof value !== 'string' || !value.trim() || value.trim().length > 80 || /\p{Cc}/u.test(value)) throw new Error('网页标题关键词需为 1–80 个字符。');
  return value.trim().toLowerCase();
}
export const BROWSERS = ['chrome.exe', 'msedge.exe', 'firefox.exe', 'brave.exe', 'vivaldi.exe', 'opera.exe', 'arc.exe', 'browser.exe', '360chrome.exe'];
export function connectionPresentation(snapshot, native = true) {
  const mode = native ? snapshot?.connection : 'radio';
  return { radio: { mode: 'radio', label: '2.4G' }, bluetooth: { mode: 'bluetooth', label: 'BT' }, wired: { mode: 'wired', label: 'Wired' } }[mode] || { mode: 'none', label: '无线办公鼠标' };
}
export function createState() {
  return { version: 3, activeId: 'daily', ...DEFAULT_PERFORMANCE,
    settings: { releaseWindow: true, startAtLogin: false, autoSwitch: true, launcherUsesDefault: false, switchNotification: true, lowBatteryNotification: true, lowBatteryThreshold: 20, preserveClientProfile: true, taskbarBattery: true, sidebarCollapsed: false, signalNotification: false, signalThresholdPercent: 80, signalDurationSeconds: 3 },
    profiles: [{ ...createProfile('daily', '默认配置'), keys: [...NORMAL_MOUSE_KEYS] }, createProfile('creative', '游戏配置'), createProfile('focus', '专注模式')],
  };
}
export function validateState(value) {
  if (!value || ![1, 2, 3].includes(value.version) || !Array.isArray(value.profiles) || value.profiles.length < 1 || value.profiles.length > 25) throw new Error('最多保存默认配置和 24 份自定义配置。');
  const ids = new Set(); const websiteOwners = new Map();
  const profiles = value.profiles.map(profile => {
    if (!profile || typeof profile.id !== 'string' || !/^[\w-]{1,64}$/.test(profile.id) || ids.has(profile.id)) throw new Error('配置 ID 无效或重复。');
    ids.add(profile.id);
    if (typeof profile.name !== 'string' || !profile.name.trim() || profile.name.length > 24) throw new Error('配置名称需为 1–24 个字符。');
    if (!Array.isArray(profile.keys) || profile.keys.length !== 11 || profile.keys.some(key => !validAction(key))) throw new Error('配置需包含 11 个有效按键。');
    const image = profile.image ?? '';
    if (typeof image !== 'string' || image.length > 180000 || (image && !/^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/]+={0,2}$/.test(image))) throw new Error('配置图片格式无效或体积过大。');
    const processes = profile.processes ?? [];
    if (!Array.isArray(processes) || processes.length > 32) throw new Error('每份配置最多绑定 32 个进程。');
    const normalized = processes.map(normalizeProcess);
    if (new Set(normalized).size !== normalized.length) throw new Error('关联应用重复。');
    const rawPaths = profile.applicationPaths ?? {};
    if (!rawPaths || typeof rawPaths !== 'object' || Array.isArray(rawPaths)) throw new Error('应用路径格式无效。');
    const applicationPaths = {};
    for (const [key, paths] of Object.entries(rawPaths)) {
      const process = normalizeProcess(key);
      if (!normalized.includes(process) || !Array.isArray(paths) || !paths.length || paths.length > 32 || Object.hasOwn(applicationPaths, process)) throw new Error('应用路径绑定无效。');
      const values = paths.map(normalizeApplicationPath);
      if (new Set(values).size !== values.length || values.some(path => path.split('\\').at(-1) !== process)) throw new Error('应用路径与程序文件名不一致或重复。');
      applicationPaths[process] = values;
    }
    if (normalized.reduce((sum, process) => sum + (applicationPaths[process]?.length || 1), 0) > 32) throw new Error('每份配置最多关联 32 个应用程序。');
    const websites = profile.websites ?? [];
    if (!Array.isArray(websites) || websites.length > 32) throw new Error('每份配置最多绑定 32 个网页标题关键词。');
    if (profile.id === DEFAULT_PROFILE_ID && (normalized.length || websites.length || Object.keys(profile.applicationNames ?? {}).length || Object.keys(rawPaths).length)) throw new Error(DEFAULT_BINDING_MESSAGE);
    const normalizedWebsites = websites.map(normalizeWebsite);
    for (const keyword of normalizedWebsites) {
      if (websiteOwners.has(keyword)) throw new Error(`网页关键词「${keyword}」已由「${websiteOwners.get(keyword)}」使用。`);
      websiteOwners.set(keyword, profile.name.trim());
    }
    const applicationNames = Object.fromEntries(normalized.flatMap(process => {
      const label = profile.applicationNames?.[process];
      return typeof label === 'string' && label.trim() && label.length <= 120 ? [[process, label.trim()]] : [];
    }));
    const performance = value.version < 3 ? { dpi: value.dpi, polling: value.polling, pointerSpeed: value.pointerSpeed ?? 10 } : profile;
    if (!Number.isInteger(performance.dpi) || performance.dpi < 800 || performance.dpi > 4000 || performance.dpi % 50 !== 0) throw new Error('DPI 需为 800–4000，步长 50。');
    if (!POLLING_RATES.includes(performance.polling)) throw new Error('报告率需为 125 / 250 / 500 / 1000 Hz。');
    if (!Number.isInteger(performance.pointerSpeed) || performance.pointerSpeed < 1 || performance.pointerSpeed > 20) throw new Error('Windows 指针速度需为 1–20。');
    const name = profile.id === 'creative' && ['设计工作', '设计+工作', '设计＋工作'].includes(profile.name.trim()) ? '游戏配置' : profile.name.trim();
    return { id: profile.id, name, image, processes: normalized, applicationNames, applicationPaths, websites: normalizedWebsites, keys: [...profile.keys], dpi: performance.dpi, polling: performance.polling, pointerSpeed: performance.pointerSpeed };
  });
  for (const [index, profile] of profiles.entries()) for (const process of profile.processes) {
    for (const path of profile.applicationPaths[process] ?? ['']) {
      const owner = applicationOwner(profiles.slice(0, index), profile.id, { executable: process, path });
      if (owner) throw new Error(`${process} 已由「${owner.name}」使用。`);
    }
  }
  if (!ids.has(DEFAULT_PROFILE_ID)) throw new Error('默认配置不能删除。');
  if (!ids.has(value.activeId)) throw new Error('当前配置不存在。');
  const selected = profiles.find(profile => profile.id === value.activeId);
  const defaults = createState().settings;
  const settings = Object.fromEntries(Object.keys(defaults).filter(key => typeof defaults[key] === 'boolean').map(key => [key, typeof value.settings?.[key] === 'boolean' ? value.settings[key] : defaults[key]]));
  const threshold = value.settings?.lowBatteryThreshold ?? defaults.lowBatteryThreshold;
  if (!Number.isInteger(threshold) || threshold < 5 || threshold > 50 || threshold % 5 !== 0) throw new Error('低电量提醒阈值需为 5–50%，步长 5%。');
  settings.lowBatteryThreshold = threshold;
  const signalThreshold = value.settings?.signalThresholdPercent ?? defaults.signalThresholdPercent;
  if (!Number.isInteger(signalThreshold) || signalThreshold < 50 || signalThreshold > 95 || signalThreshold % 5 !== 0) throw new Error('信号不稳提醒阈值需为 50–95%，步长 5%。');
  const signalDuration = value.settings?.signalDurationSeconds ?? defaults.signalDurationSeconds;
  if (![3, 5, 10].includes(signalDuration)) throw new Error('信号不稳提醒持续时间需为 3 / 5 / 10 秒。');
  settings.signalThresholdPercent = signalThreshold;
  settings.signalDurationSeconds = signalDuration;
  return { version: 3, activeId: value.activeId, dpi: selected.dpi, polling: selected.polling, pointerSpeed: selected.pointerSpeed, settings, profiles };
}
export function switchProfile(state, id) {
  if (!state.profiles.some(profile => profile.id === id)) throw new Error('配置不存在。');
  return validateState({ ...state, activeId: id });
}
export function setProfilePreference(state, id, field, value) {
  if (!['dpi', 'polling', 'pointerSpeed'].includes(field)) throw new Error('设置项无效。');
  if (!state.profiles.some(profile => profile.id === id)) throw new Error('配置不存在。');
  return validateState({ ...state, profiles: state.profiles.map(profile => profile.id === id ? { ...profile, [field]: value } : profile) });
}
export function profileForProcess(state, executable, applicationPath = '') {
  if (!state.settings.autoSwitch || !executable) return null;
  const name = normalizeProcess(executable);
  if (state.settings.launcherUsesDefault && isLauncher(name)) return state.profiles.find(profile => profile.id === DEFAULT_PROFILE_ID) || null;
  let path = ''; try { if (applicationPath) path = normalizeApplicationPath(applicationPath); } catch { /* An unreadable path cannot match an exact rule. */ }
  return state.profiles.find(profile => profile.id !== DEFAULT_PROFILE_ID && profile.processes.includes(name)
    && (!profile.applicationPaths?.[name]?.length || profile.applicationPaths[name].includes(path))) || state.profiles.find(profile => profile.id === DEFAULT_PROFILE_ID) || null;
}
export function profileForForeground(state, executable, title = '', applicationPath = '') {
  if (!state.settings.autoSwitch || !executable) return null;
  const process = normalizeProcess(executable);
  if (BROWSERS.includes(process)) {
    const text = title.toLowerCase();
    const matches = state.profiles.filter(profile => profile.id !== DEFAULT_PROFILE_ID).flatMap(profile => (profile.websites ?? []).filter(keyword => text.includes(keyword)).map(keyword => ({ profile, keyword })));
    matches.sort((a, b) => [...b.keyword].length - [...a.keyword].length);
    if (matches.length) return matches[0].profile;
  }
  return profileForProcess(state, process, applicationPath);
}
export function keyDiff(before, after) {
  if (before.length !== 11 || after.length !== 11) throw new Error('需要完整的 11 键配置。');
  return after.flatMap((action, index) => before[index] === action ? [] : [{ index, action }]);
}
