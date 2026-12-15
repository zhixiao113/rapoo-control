import { createAboutPage, aboutIcon } from './about.js';
import { createCrossDevices } from './cross-device.js';
import { createInstallation } from './installation.js';
import { createGlobalHotkey } from './global-hotkey.js';
import { createCursorSkins } from './cursor-skins.js';
import { capturedShortcut, shortcutAction } from './key-capture.js';
import { applicationKey, applicationOwner, applicationSelected, updateApplicationBinding } from './application-bindings.js';
import { pollingRateSegments, signalThresholdOptions } from './polling-view.js';
import { ACTIONS, BUTTONS, DEFAULT_KEYS, NORMAL_MOUSE_KEYS, DEFAULT_PROFILE_ID, canEditKey, normalizeDefaultProfile, DPI_LEVELS, POLLING_RATES, SINGLE_KEYS, MODIFIER_KEYS, COMMON_PROCESSES, STORAGE_KEY, createState, createProfile, validateState, switchProfile, setProfilePreference, profileForProcess, actionLabel, normalizeProcess, normalizeWebsite, clearDefaultBindings, DEFAULT_BINDING_MESSAGE, connectionPresentation } from './store.js';
const app = document.querySelector('#app');
const dialog = document.querySelector('#editor');
const toast = document.querySelector('#toast');
const nativeHost = Boolean(window.__TAURI__?.core?.invoke);
const invokeNative = (command, args) => window.__TAURI__.core.invoke(command, args);
let nativeReady = !nativeHost;
let nativeBusy = false;
const cursorSkins = createCursorSkins({ native: nativeHost, invoke: invokeNative, notify, repaint: render });
const aboutPage = createAboutPage({ repaint: () => { if (view === 'about') render(); }, native: nativeHost, invoke: invokeNative, canInstall: () => nativeReady && !nativeBusy && !dialog.open });
const globalHotkey = createGlobalHotkey({ native: nativeHost, invoke: invokeNative, repaint: () => { if (view === 'settings') render(); }, notify, ready: () => nativeReady && !nativeBusy });
const installationPage = createInstallation({ native: nativeHost, invoke: invokeNative, repaint: () => { if (view === 'settings') render(); }, notify, ready: () => nativeReady && !nativeBusy });
const APP_VERSION = '0.3.54';
let nativeDefaults = [];
let nativeSnapshot = null;
let applicationCatalog = null;
let catalogRequest = null;
let editorComposing = false;
const previewApplications = [
  { name: 'Google Chrome', executable: 'chrome.exe', source: 'installed' },
  { name: 'Microsoft Edge', executable: 'msedge.exe', source: 'installed' },
  { name: 'Visual Studio Code', executable: 'code.exe', source: 'installed' },
  { name: '微信', executable: 'wechat.exe', source: 'installed' },
  { name: 'Adobe Photoshop', executable: 'photoshop.exe', source: 'installed' },
];
let nativeMessage = '正在连接 MT760…';
let nativeRevision = -1;
let pendingNativeView = null;
let nativeAppliedId = null;
let bindingStatus = null;
let profileLocked = false;
let pollingSnapshot = null;
document.documentElement.toggleAttribute('data-native', nativeHost);
const diagramObserver = new ResizeObserver(updateLeaderLines);
const paths = {
  mouse: '<rect x="7" y="2" width="10" height="20" rx="5"/><path d="M12 2v7m-5 0h10"/>',
  target: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="5"/><circle cx="12" cy="12" r="1"/>',
  layers: '<path d="m12 3 10 5-10 5L2 8Zm-9 10 9 5 9-5M3 18l9 5 9-5"/>',
  settings: '<path d="m9 3 6 0 1 3 3 1 2 5-2 3-1 4-5 2-3-2-4-1-2-5 2-3 1-4Z"/><circle cx="12" cy="12" r="3"/>',
  cross: '<rect x="2" y="4" width="8" height="7" rx="1"/><rect x="14" y="13" width="8" height="7" rx="1"/><path d="M13 7h7m-2-2 2 2-2 2M11 17H4m2-2-2 2 2 2"/>',
  receiver: '<rect x="6" y="8" width="12" height="13" rx="2"/><path d="M9 8V3h6v5m-3-3h.01"/>',
  laptop: '<rect x="4" y="4" width="16" height="12" rx="2"/><path d="m4 16-2 3h20l-2-3"/>',
  plus: '<path d="M12 5v14M5 12h14"/>', check: '<path d="m5 12 4 4L19 6"/>',
  pen: '<path d="m15 4 5 5M4 20l2-7L17 2l5 5-11 11Zm2-7 5 5"/>',
  trash: '<path d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7"/>',
  close: '<path d="m6 6 12 12M6 18 18 6"/>', minus: '<path d="M5 12h14"/>',
  expand: '<rect x="5" y="5" width="14" height="14" rx="2"/>',
  keyboard: '<rect x="2" y="5" width="20" height="14" rx="3"/><path d="M6 9h1m4 0h1m4 0h1M6 13h1m4 0h1m4 0h1M7 16h10"/>',
  image: '<rect x="3" y="3" width="18" height="18" rx="3"/><circle cx="8" cy="8" r="2"/><path d="m3 17 6-6 4 4 3-3 5 5"/>',
  process: '<rect x="3" y="4" width="18" height="14" rx="2"/><path d="M8 22h8m-4-4v4M3 8h18"/>',
  search: '<circle cx="10" cy="10" r="6"/><path d="m15 15 6 6"/>',
  pointer: '<path d="m5 3 14 10-7 1-3 7Z"/>',
  activity: '<path d="M3 12h4l3-8 4 16 3-8h4"/>',
  bell: '<path d="M18 8a6 6 0 0 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9M10 21h4"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  panelCollapse: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M9 4v16"/><path d="m13 9 3 3-3 3"/>',
};
const icon = name => name === 'mouse' ? '<img class="icon" src="./assets/mouse-status.svg" alt="" aria-hidden="true">' : `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[name] || paths.mouse}</svg>`;
const esc = value => String(value).replace(/[&<>"']/g, char => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[char]);
let state;
let hadStoredState = false;
let storageWarning = '';
try { const stored = localStorage.getItem(STORAGE_KEY); state = stored ? validateState(clearDefaultBindings(JSON.parse(stored))) : createState(); hadStoredState = Boolean(stored); }
catch { state = createState(); storageWarning = '原有本地数据无法加载，暂使用默认预览；原数据未覆盖。'; }
if (!nativeHost) state = normalizeDefaultProfile(state);
const crossDevices = createCrossDevices({
  native: nativeHost,
  snapshot: () => nativeSnapshot,
  icon,
  repaint: () => { if (view === 'cross') render(); },
  sendOther: () => invokeNative('switch_to_other_receiver'),
  checkLocal: () => invokeNative('check_local_receiver'),
  legacyApi: {
    pending: () => invokeNative('legacy_binding_pending'),
    restore: () => invokeNative('restore_legacy_binding'),
  },
  notify,
});
const requestedView = new URLSearchParams(location.search).get('view');
let view = ['rate', 'keys', 'dpi', 'profiles', 'cross', 'skins', 'settings', 'about'].includes(requestedView) ? requestedView : 'keys';
let collapsed = false;
let expanded = false;
let sidebarAnim = '';
let profileDraft = null;
let keyDraft = null;
let returnFocus = null;
let foregroundProcess = '';
let toastTimer;
let renderedView = null;
const active = () => state.profiles.find(profile => profile.id === state.activeId);
const imageSource = profile => profile.image || `./assets/profile-${profile.id === 'creative' ? 'gaming' : profile.id === 'focus' ? 'focus' : 'daily'}.svg`;
function notify(message) {
  toast.textContent = message; toast.classList.add('show');
  mountToast();
  clearTimeout(toastTimer); toastTimer = setTimeout(() => {
    toast.classList.remove('show');
    if (typeof toast.showPopover === 'function' && toast.matches(':popover-open')) toast.hidePopover();
  }, 3500);
}
function mountToast() {
  const visible = toast.classList.contains('show');
  if (typeof toast.showPopover === 'function') {
    if (toast.matches(':popover-open')) toast.hidePopover();
    toast.setAttribute('popover', 'manual');
    document.body.append(toast);
    if (visible) toast.showPopover(); // Re-enter after any modal in the top layer.
  } else {
    // Older WebViews: a fixed-position child paints above the modal backdrop.
    (dialog.open ? dialog : document.body).append(toast);
  }
}
function setBusy(value) {
  nativeBusy = value; app.inert = nativeHost && (!nativeReady || value);
  document.documentElement.toggleAttribute('data-busy', value);
  dialog.querySelectorAll('button[type="submit"]').forEach(button => { button.disabled = value || Boolean(profileDraft?.imagePending); });
  if (!value && pendingNativeView) { const view = pendingNativeView; pendingNativeView = null; adoptNativeView(view); }
  if (nativeHost) { const status = app.querySelector('.status-bar > span'); if (status) status.textContent = nativeStatus(); }
}
function nativeStatus() {
  if (!nativeReady) return '正在读取设备配置…';
  if (nativeBusy) return '正在应用设置…';
  if (nativeReady && nativeSnapshot?.connected && nativeAppliedId !== state.activeId) return 'MT760 已连接 · 当前文档尚未应用';
  return nativeMessage;
}
async function save(next, message = '') {
  if (nativeHost && (!nativeReady || nativeBusy)) { notify(nativeBusy ? '正在应用上一项设置，请稍候。' : '正在读取设备，请稍候。'); return false; }
  try {
    next = validateState(next);
    if (nativeHost) {
      setBusy(true);
      const view = await invokeNative('save_state', { ui: next, revision: nativeRevision });
      adoptNativeView(view, false); next = state;
      try { localStorage.setItem(STORAGE_KEY, JSON.stringify(next)); } catch { /* Native disk state remains authoritative. */ }
    } else localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    state = next;
    if (!nativeHost && !state.settings.switchNotification) previewNoticeTimes.clear();
    render(); if (message) notify(message); return true;
  } catch (error) {
    if (nativeHost) { try { adoptNativeView(await invokeNative('load_state'), false); render(); } catch { /* Keep the last confirmed UI state. */ } }
    notify(`未保存：${error?.message || String(error)}`); return false;
  }
  finally { if (nativeHost) setBusy(false); }
}
async function chooseProfile(id) {
  if (!nativeHost) { await choosePreviewProfile(id); return; }
  if (!nativeReady || nativeBusy) { notify('设备操作处理中，请稍候。'); return; }
  setBusy(true);
  try { adoptNativeView(await invokeNative('apply_profile', { id })); }
  catch (error) {
    try { adoptNativeView(await invokeNative('load_state')); } catch { /* Preserve the last confirmed view if synchronization also fails. */ }
    notify(`未应用：${error}`);
  }
  finally { setBusy(false); }
}
const previewNoticeTimes = new Map();
async function choosePreviewProfile(id) {
  const changed = state.activeId !== id;
  if (!await save(switchProfile(state, id))) return;
  if (!state.settings.switchNotification) previewNoticeTimes.clear();
  if (!changed) return;
  if (toast.textContent.startsWith('已切换至：')) {
    clearTimeout(toastTimer); toast.classList.remove('show');
    if (typeof toast.hidePopover === 'function' && toast.matches(':popover-open')) toast.hidePopover();
  }
  if (!state.settings.switchNotification || id === 'daily') return;
  const now = performance.now();
  for (const [profileId, at] of previewNoticeTimes) if (now - at >= 10000) previewNoticeTimes.delete(profileId);
  if (previewNoticeTimes.has(id)) return;
  previewNoticeTimes.set(id, now);
  notify(`已切换至：${active().name}`);
}
function focusSelector(element) {
  if (!element || !app.contains(element)) return null;
  if (element.id) return `#${CSS.escape(element.id)}`;
  for (const attribute of element.attributes) {
    if (attribute.name.startsWith('data-')) return `${element.tagName.toLowerCase()}[${attribute.name}="${CSS.escape(attribute.value)}"]`;
  }
  return null;
}
function openDialog(label = '设置') { returnFocus = focusSelector(document.activeElement); dialog.setAttribute('aria-label', label); dialog.showModal(); mountToast(); }
function navigate(nextView) { cursorSkins.leave(); view = nextView; collapsed = false; history.replaceState(null, '', `?view=${view}`); render(); if (view === 'cross' && nativeReady) void crossDevices.enter(); if (view === 'about') void aboutPage.enter(); if (view === 'settings') { void globalHotkey.enter(); void installationPage.enter(); } if (view === 'skins') { cursorSkins.observe(); void cursorSkins.enter(); } }
function sidebar() {
  const connection = connectionPresentation(nativeSnapshot, nativeHost);
  return `<aside class="sidebar${state.settings.sidebarCollapsed ? ' sidebar-collapsed' : ''}${sidebarAnim ? ` sidebar-anim-${sidebarAnim}` : ''}"><a class="brand" href="./"><img class="brand-mark" src="./assets/app-icon.svg" alt=""><div><b>Rapoo Control</b><small>MT760 CONTROL CENTER</small></div></a><div class="device"><span class="device-icon">${icon('mouse')}</span><div><b>MT760</b><small class="connection-label ${connection.mode}">${connection.label}</small></div><span class="device-dot ${connection.mode}"></span></div><div class="nav-caption">设备设置</div><nav aria-label="功能页面">${[['rate', 'activity', '实时回报率'], ['keys', 'mouse', '按键设置'], ['dpi', 'target', 'DPI 与性能'], ['profiles', 'layers', '配置文档'], ['cross', 'cross', '跨设备'], ['skins', 'pointer', '\u6307\u9488\u76ae\u80a4'], ['settings', 'settings', '软件设置']].map(([id, symbol, label]) => `<button class="nav-item ${view === id ? 'active' : ''}" data-view="${id}" ${view === id ? 'aria-current="page"' : ''}>${icon(symbol)}<span>${label}</span></button>`).join('')}</nav><div class="sidebar-bottom"><button class="nav-item sidebar-about ${view === 'about' ? 'active' : ''}" data-view="about" ${view === 'about' ? 'aria-current="page"' : ''}>${aboutIcon('info')}<span>关于</span></button><button class="nav-item sidebar-toggle" data-setting="sidebarCollapsed" aria-label="${state.settings.sidebarCollapsed ? '展开侧边栏' : '收起侧边栏'}" title="${state.settings.sidebarCollapsed ? '展开侧边栏' : '收起侧边栏'}">${icon('panelCollapse')}<span>${state.settings.sidebarCollapsed ? '展开' : '收起'}</span></button><section class="battery-card" aria-label="鼠标电量"><div><span>MT760</span><b>${nativeHost ? nativeSnapshot?.battery == null ? '--' : `${nativeSnapshot.battery}%` : '81%'}</b></div><div class="battery-track" role="progressbar" aria-label="${nativeHost ? 'MT760 电量' : 'MT760 示例电量'}" aria-valuemin="0" aria-valuemax="100" ${!nativeHost || nativeSnapshot?.battery != null ? `aria-valuenow="${nativeHost ? nativeSnapshot.battery : 81}"` : ''}><span style="width:${nativeHost ? nativeSnapshot?.battery ?? 0 : 81}%"></span></div></section><div class="sidebar-version"><span>${nativeHost ? '本地应用' : '本地预览'}</span><span>${APP_VERSION}</span></div></div></aside>`;
}
function windowBar() {
  return `<header class="top-bar" data-tauri-drag-region><div class="user-chip"><span class="avatar" aria-hidden="true"><svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="8" r="4"/><path d="M4 21c0-4 3.6-6 8-6s8 2 8 6"/></svg></span><div class="user-meta"><b>本地用户</b><small>MT760 无线办公鼠标</small></div><span class="top-sep"></span>${profileSelect()}</div><div class="window-actions"><span class="device-pill">MT760</span><button class="icon-btn" data-action="collapse" aria-label="收起设置窗口">${icon('minus')}</button><button class="icon-btn" data-action="expand" aria-label="切换宽屏预览">${icon('expand')}</button><button class="icon-btn window-close" data-action="collapse" aria-label="关闭设置窗口预览">${icon('close')}</button></div></header>`;
}
function profileSelect() {
  return `<label class="profile-drop"><span>配置</span><select id="profile-select" aria-label="当前配置">${state.profiles.map(profile => `<option value="${esc(profile.id)}" ${state.activeId === profile.id ? 'selected' : ''}>${esc(profile.name)}</option>`).join('')}</select></label>`;
}
function pageHeader(title, action = '') { return `<div class="page-header"><h1>${title}</h1>${action}</div>`; }
const callouts = [
  // Anchor pixels on the original 868×1259 image, before object-fit scaling.
  { i: 0, side: 'left', y: 18, imageX: 340, imageY: 240 },
  { i: 5, side: 'left', y: 32, imageX: 310, imageY: 600 },
  { i: 7, side: 'left', y: 46, imageX: 400, imageY: 640 },
  { i: 8, side: 'left', y: 60, imageX: 450, imageY: 735 },
  { i: 6, side: 'left', y: 74, imageX: 338, imageY: 755 },
  { i: 9, side: 'right', y: 12, imageX: 451, imageY: 161 },
  { i: 1, side: 'right', y: 25, imageX: 486, imageY: 208 },
  { i: 10, side: 'right', y: 38, imageX: 519, imageY: 254 },
  { i: 2, side: 'right', y: 51, imageX: 690, imageY: 335 },
  { i: 4, side: 'right', y: 64, imageX: 624, imageY: 431 },
];
function updateLeaderLines() {
  const diagram = app.querySelector('.mouse-diagram');
  const img = diagram?.querySelector('.diagram-mouse');
  if (!img?.naturalWidth || !img.naturalHeight) return;
  const stage = diagram.getBoundingClientRect();
  const box = img.getBoundingClientRect();
  const scale = Math.min(box.width / img.naturalWidth, box.height / img.naturalHeight);
  const width = img.naturalWidth * scale;
  const height = img.naturalHeight * scale;
  const left = box.left - stage.left + (box.width - width) / 2;
  const top = box.top - stage.top + (box.height - height) / 2;
  diagram.querySelector('.leader-lines').setAttribute('viewBox', `0 0 ${stage.width} ${stage.height}`);
  const lines = diagram.querySelectorAll('.leader-lines polyline');
  callouts.forEach((point, index) => {
    const marker = diagram.querySelector(`[data-key="${point.i}"] .callout-point`).getBoundingClientRect();
    const startX = marker.left - stage.left + marker.width / 2;
    const startY = marker.top - stage.top + marker.height / 2;
    const targetX = left + point.imageX * scale;
    const targetY = top + point.imageY * scale;
    const elbowX = point.side === 'left' ? Math.min(startX + stage.width * .19, targetX - 20) : Math.max(startX - stage.width * .19, targetX + 20);
    lines[index].setAttribute('points', `${startX},${startY} ${elbowX},${startY} ${targetX},${targetY}`);
  });
}
function rateView() {
  const s = pollingSnapshot || {};
  const live = Number(s.currentHz) || 0;
  const peak = Number(s.peakHz) || 0;
  const fluctuation = Number(s.fluctuationHz) || 0;
  const anomalies = Array.isArray(s.anomalies) ? s.anomalies : [];
  const samples = Array.isArray(s.samples) ? s.samples : [];
  const polling = Number(s.polling) || state.polling;
  const moving = s.moving === true;
  const connected = s.connected !== false;
  const liveText = nativeHost && connected ? String(live) : '--';
  const header = pageHeader('实时回报率', '<span class="live-badge' + (moving ? ' active' : '') + '">' + (nativeHost ? (connected ? (moving ? '后台监控中' : '等待鼠标移动') : '设备未连接') : '本地预览') + '</span>');
  const metrics = '<div class="metric-grid">' + [
    ['实时回报率', liveText, 'Hz', 'metric-live'],
    ['近 60 秒波动', fluctuation ? '±' + Math.round(fluctuation / 2) : '--', 'Hz', ''],
    ['近 60 秒峰值', peak || '--', 'Hz', ''],
    ['异常间隔', anomalies.length, '次', 'event-count'],
  ].map(([label, value, unit, cls]) => '<section class="surface metric' + (cls ? ' ' + cls : '') + '"><span>' + label + '</span><output>' + value + '</output><small>' + unit + '</small></section>').join('') + '</div>';
  const grid = (() => {
    const min = Math.round(polling * 0.75);
    const max = Math.round(polling * 1.15);
    const gridLines = [1.1, 1, 0.9, 0.8].map((m) => {
      const value = Math.round(polling * m);
      const y = 18 + (max - value) / (max - min) * 296;
      return '<line class="chart-grid-line" data-ratio="' + m + '" x1="50" y1="' + y + '" x2="884" y2="' + y + '"/><text class="chart-axis-label" data-ratio="' + m + '" x="44" y="' + (y + 4) + '" text-anchor="end">' + value + '</text>' + (m === 1 ? '<line class="chart-target-line" data-ratio="1" x1="50" y1="' + y + '" x2="884" y2="' + y + '"/>' : '');
    }).join('');
    const newestAt = Date.now();
    const segments = pollingRateSegments(samples, polling, newestAt);
    const trace = segments.map(points => '<polyline class="chart-trace" points="' + points + '"/>').join('');
    return '<div class="chart-stage"><svg class="rate-chart" viewBox="0 0 900 310" preserveAspectRatio="none" role="img" aria-label="实时回报率曲线">' + gridLines + trace + '</svg></div><div class="chart-caption"><span>60 秒前</span><span>采样时间</span><span>现在</span></div>';
  })();
  const anomalyRows = anomalies.slice(-5).map((a) => {
    const t = new Date(Number(a.atMs) || Date.now());
    const time = t.toLocaleTimeString('zh-CN', { hour12: false });
    return '<div class="event-row"><span>' + time + '</span><span>' + (Number(a.minimumHz) || 0) + ' Hz</span><span>' + (Number(a.maximumIntervalMs) || 0) + ' ms</span><span>' + Math.round((Number(a.durationMs) || 0) / 1000) + ' 秒</span><span class="event-recovered">' + (a.active ? '进行中' : a.recovered === false ? '监测中断' : '已恢复') + '</span></div>';
  }).join('');
  const eventCard = '<section class="surface event-card"><div class="card-heading"><h2>' + icon('clock') + ' 异常间隔记录</h2><small>最近 ' + anomalies.length + ' 次</small></div>' + (anomalyRows || '<p class="empty-hint">' + (nativeHost ? '暂无异常间隔记录。' : '接入设备后显示真实记录。') + '</p>') + '<p class="event-note">按移动输入的异常低频率与间隔估算，不等同于 USB 物理丢包；静止或休眠不计入。</p></section>';
  const alertMain = '<div class="alert-main"><span class="alert-icon">' + icon('bell') + '</span><div><h2>信号不稳提醒</h2><p>回报率持续低于阈值时，在右下角提示信号不稳。</p></div><button class="switch' + (state.settings.signalNotification ? ' on' : '') + '" data-setting="signalNotification" role="switch" aria-checked="' + Boolean(state.settings.signalNotification) + '" aria-label="信号不稳提醒"><span></span></button></div>';
  const alertRule = '<div class="alert-rule' + (state.settings.signalNotification ? ' enabled' : '') + '"><label for="signal-threshold">低于</label><select id="signal-threshold" aria-label="信号不稳提醒阈值" class="text-input" ' + (state.settings.signalNotification ? '' : 'disabled') + '>' + signalThresholdOptions().map(v => '<option value="' + v + '" ' + (state.settings.signalThresholdPercent === v ? 'selected' : '') + '>' + v + '%</option>').join('') + '</select><label for="signal-duration">并持续</label><select id="signal-duration" aria-label="信号不稳提醒持续时间" class="text-input" ' + (state.settings.signalNotification ? '' : 'disabled') + '>' + [3, 5, 10].map(v => '<option value="' + v + '" ' + (state.settings.signalDurationSeconds === v ? 'selected' : '') + '>' + v + ' 秒</option>').join('') + '</select><span>时提醒</span></div>';
  const alertCard = '<section class="surface alert-card">' + alertMain + alertRule + '</section>';
  return header + metrics + '<section class="surface chart-card"><div class="chart-heading"><h2>' + icon('activity') + ' 回报率趋势 <span class="live-badge' + (moving ? ' active' : '') + '">' + (moving ? '实时' : '待机') + '</span></h2><div class="chart-reading"><output class="chart-live">' + liveText + '</output><small>Hz</small><span>当前回报率 · 持续更新</span></div><div class="rate-pill">' + polling + ' Hz 档位</div></div>' + grid + '<div class="chart-footer"><span class="instruction">' + icon('info') + ' 移动鼠标时采集输入事件；静止时频率下降不代表设备异常。</span><span>近 60 秒</span></div></section>' + eventCard + alertCard;
}
function keysView() {
  return `<section class="key-surface"><div class="mouse-diagram"><img class="diagram-mouse" src="./assets/mt760-silver.png" alt="MT760 银色鼠标按键示意图"><svg class="leader-lines" viewBox="0 0 1000 560" preserveAspectRatio="none" aria-hidden="true"><defs><linearGradient id="leader-line-gradient" x1="0" y1="0" x2="1" y2="0" gradientUnits="objectBoundingBox"><stop offset="0" stop-color="#91a8c2"/><stop offset=".52" stop-color="#849dbb"/><stop offset="1" stop-color="#9aaec8"/></linearGradient><filter id="leader-line-glow" x="-30%" y="-80%" width="160%" height="260%" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="1.65" result="blur"/><feFlood flood-color="#74a8e7" flood-opacity=".58" result="blue"/><feComposite in="blue" in2="blur" operator="in" result="halo"/><feMerge><feMergeNode in="halo"/><feMergeNode in="SourceGraphic"/></feMerge></filter></defs>${callouts.map(({ i }) => `<polyline data-key="${i}"/>`).join('')}</svg>${callouts.map(({ i, side, y }) => `<button class="callout ${side}" style="--y:${y}%" data-key="${i}" aria-label="设置${BUTTONS[i]}，当前${esc(actionLabel(active().keys[i]))}"><span class="callout-label">${esc(actionLabel(active().keys[i]))}</span><span class="callout-point"></span></button>`).join('')}</div></section>`;
}
function speedDial() {
  const degrees = -135 + (state.pointerSpeed - 1) / 19 * 270;
  const marks = Array.from({ length: 20 }, (_, i) => `<i style="--angle:${-135 + i / 19 * 270}deg" class="${i < state.pointerSpeed ? 'lit' : ''}"></i>`).join('');
  return `<section class="surface pointer-card"><h2>${icon('pointer')} Windows 指针速度设置</h2><div class="speed-dial"><div class="dial-track"></div><div class="dial-marks">${marks}</div><div class="dial-needle" style="transform:rotate(${degrees}deg)"></div><div class="dial-value"><output id="pointer-output">${state.pointerSpeed}</output><span>SPEED</span></div><span class="dial-min">1</span><span class="dial-max">20</span></div><label class="sr-only" for="pointer-range">Windows 指针速度</label><input id="pointer-range" type="range" min="1" max="20" step="1" value="${state.pointerSpeed}"><div class="range-labels"><span>慢</span><span>快</span></div></section>`;
}
function dpiView() {
  return `${pageHeader('DPI 与性能')}<div class="performance-layout"><section class="surface dpi-card"><h2>指针灵敏度</h2><div class="dpi-value"><output id="dpi-output">${state.dpi}</output><span>DPI</span></div><div class="dpi-slider"><label class="sr-only" for="dpi-range">DPI 灵敏度</label><input id="dpi-range" type="range" min="800" max="4000" step="50" value="${state.dpi}"><div class="range-labels"><span>800</span><span>4000</span></div></div><div class="dpi-levels">${DPI_LEVELS.map(dpi => `<button class="dpi-level ${state.dpi === dpi ? 'active' : ''}" data-dpi="${dpi}" aria-pressed="${state.dpi === dpi}">${dpi}</button>`).join('')}</div></section><div class="performance-side"><section class="surface polling-card"><h2>USB 报告率</h2><div class="polling-options">${POLLING_RATES.map(rate => `<button class="polling-option ${rate === state.polling ? 'active' : ''}" data-polling="${rate}" aria-pressed="${rate === state.polling}">${rate}<span>Hz</span></button>`).join('')}</div></section>${speedDial()}</div></div>`;
}
function profilesView() {
  return `${pageHeader('配置文档', `<button class="button primary" data-action="new-profile">${icon('plus')} 新建配置</button>`)}<div class="profile-grid">${state.profiles.map(profile => `<article class="profile-card ${profile.id === state.activeId ? 'active' : ''}"><button class="profile-select-card" data-profile="${esc(profile.id)}" aria-label="使用配置 ${esc(profile.name)}" aria-pressed="${profile.id === state.activeId}"><span class="profile-cover ${profile.image ? 'custom' : ''}"><img src="${esc(imageSource(profile))}" alt="${esc(profile.name)}">${profile.id === state.activeId ? `<span class="selected-check">${icon('check')}</span>` : ''}</span><span class="profile-name">${esc(profile.name)}</span></button><div class="profile-actions"><button class="icon-btn" data-edit-profile="${esc(profile.id)}" aria-label="编辑配置 ${esc(profile.name)}">${icon('pen')}</button><button class="icon-btn" data-delete-profile="${esc(profile.id)}" aria-label="删除配置 ${esc(profile.name)}" ${profile.id === DEFAULT_PROFILE_ID || state.profiles.length === 1 ? 'disabled' : ''}>${icon('trash')}</button></div></article>`).join('')}</div>`;
}
function settingRow(key, title, subtitle) {
  if (key === 'autoSwitch' && profileLocked) subtitle = '当前配置已临时锁定，在托盘右键菜单解除；手动选择仍可切换，重启自动解除。';
  return `<div class="setting-row"><div><h3>${title}</h3>${subtitle ? `<p>${subtitle}</p>` : ''}</div><button class="switch ${state.settings[key] ? 'on' : ''}" data-setting="${key}" role="switch" aria-label="${title}" aria-checked="${state.settings[key]}"><span></span></button></div>`;
}
function settingsView() {
  const processList = [...new Set(state.profiles.flatMap(profile => profile.processes))];
  return `${pageHeader('软件设置')}<section class="surface settings-card"><h2>启动与后台</h2>${settingRow('releaseWindow', '关闭窗口时释放界面', nativeHost ? '设置窗口关闭后由托盘继续运行。' : '关闭设置窗口后保留原生后台的设计偏好。')}${settingRow('preserveClientProfile', '客户端获得焦点时保留当前配置', '开启后回到本软件不切换配置，便于查看和修改；关闭后回默认配置。需开启自动切换。')}${settingRow('taskbarBattery', '底部导航栏电量显示', '在 Windows 任务栏显示鼠标图标和电量百分比，关闭后隐藏。')}${settingRow('startAtLogin', '开机启动', '')}${settingRow('switchNotification', '配置切换时显示提示', '自定义配置切换成功后提示约 2 秒，同一配置 10 秒内不重复提示；恢复默认时静默，失败仍显示原因。')}${settingRow('launcherUsesDefault', '启动器使用默认配置', '开启后启动器在前台时使用默认配置，进入游戏后切换对应配置；关闭时保持原有行为。需开启自动切换。')}${settingRow('autoSwitch', '按前台应用自动切换配置', '在配置编辑中添加应用或网页标题关键词；离开绑定应用 1.5 秒后恢复默认，期间返回则取消。')}</section>${installationPage.render()}${globalHotkey.render(profileLocked)}${nativeHost ? '<section class="surface native-settings"><p>按键、DPI、报告率和 Windows 指针速度随前台应用或匹配的网页标题一起切换。</p><button class="button secondary" data-action="quit">退出应用</button></section>' : `<section class="surface process-preview"><h2>进程切换预览<span class="preview-badge">交互演示</span></h2><label for="foreground-process">前台进程</label><select class="text-input" id="foreground-process"><option value="">选择进程</option>${processList.map(process => `<option value="${esc(process)}" ${foregroundProcess === process ? 'selected' : ''}>${esc(process)}</option>`).join('')}</select></section>`}`;
}
function bindingOverview() {
  const status = bindingStatus;
  const phase = {active:'已生效',pending:'等待切换',switching:'正在切换',error:'切换未完成',disabled:'已关闭',held:'保留当前配置',locked:'已临时锁定',unavailable:'等待 2.4G 配置通道',unknown:'无法识别前台应用'}[status?.phase] || '等待前台应用';
  return `<section class="surface binding-overview" aria-label="应用自动切换状态"><div><h2>应用自动切换</h2><span>${esc(phase)}</span></div>${status ? `<dl><dt>匹配应用</dt><dd title="${esc(status.path || '')}">${esc(status.application || '未知应用')}</dd><dt>匹配配置</dt><dd>${esc(status.profileName)}</dd><dt>匹配方式</dt><dd>${esc(status.rule)}</dd><dt>当前配置</dt><dd>${esc(active().name)}</dd></dl>` : '<p>进入已绑定的应用后，这里会显示匹配结果。</p>'}</section>`;
}
function batterySettings() {
  return `<section class="surface settings-card"><h2>电量提醒</h2>${settingRow('lowBatteryNotification', '低电量提醒', '达到阈值时提醒一次；电量恢复后再次降低才会重新提醒，短暂断连不会重复提醒。')}<div class="setting-row"><div><h3><label for="battery-threshold">提醒阈值</label></h3><p>低于或等于此电量时，在右下角显示提醒。</p></div><select id="battery-threshold" class="text-input battery-threshold" ${state.settings.lowBatteryNotification ? '' : 'disabled'}>${Array.from({ length: 10 }, (_, index) => (index + 1) * 5).map(value => `<option value="${value}" ${state.settings.lowBatteryThreshold === value ? 'selected' : ''}>${value}%</option>`).join('')}</select></div></section>`;
}
function render() {
  const focused = focusSelector(document.activeElement);
  const previousMain = app.querySelector('main');
  const previousScrollTop = renderedView === view ? previousMain?.scrollTop ?? 0 : 0;
  diagramObserver.disconnect();
  document.documentElement.dataset.design = 'blue';
  document.documentElement.toggleAttribute('data-native-ready', nativeReady);
  app.inert = nativeHost && (!nativeReady || nativeBusy);
  app.innerHTML = `<div class="workspace-caption"><span>${icon('mouse')} rapoo <b>/ control</b></span><span>MT760 · WINDOWS</span></div><div class="app-window ${expanded ? 'expanded' : ''}">${sidebar()}<div class="window-main">${windowBar()}<main>${collapsed ? `<section class="collapsed-view">${icon('mouse')}<h1>设置窗口已收起</h1><button class="button primary" data-action="reopen">打开设置</button></section>` : ({ rate: rateView, keys: keysView, dpi: dpiView, profiles: profilesView, cross: crossDevices.render, skins: cursorSkins.render, settings: settingsView, about: () => aboutPage.render(APP_VERSION) })[view]()}</main><footer class="status-bar"><span><i></i> ${nativeHost ? esc(nativeStatus()) : '界面预览 · 未连接设备'}</span><span>${state.dpi} DPI<span class="status-separator">/</span>${state.polling} Hz<span class="status-separator">/</span>${esc(active().name)}</span></footer></div></div>${nativeHost ? '' : '<div class="preview-note">电量为示例；按键、指针速度和进程切换仅在本地预览。</div>'}`;
  renderedView = view;
  if (view === 'settings' && !collapsed) app.querySelector('main').insertAdjacentHTML('beforeend', batterySettings() + bindingOverview());
  const nextMain = app.querySelector('main');
  if (nextMain && previousScrollTop) nextMain.scrollTop = previousScrollTop;
  if (focused) app.querySelector(focused)?.focus({ preventScroll: true });
  cursorSkins.mountPreviews(app);
  const diagram = app.querySelector('.mouse-diagram');
  if (diagram) {
    diagramObserver.observe(diagram);
    diagramObserver.observe(diagram.querySelector('.diagram-mouse'));
    diagram.querySelector('.diagram-mouse').addEventListener('load', updateLeaderLines, { once: true });
    updateLeaderLines();
  }
}
function showKeyEditor(index) {
  if (!canEditKey(state.activeId, index)) { notify('无法在默认配置更改'); return; }
  const persistedAction = active().keys[index];
  const defaults = state.activeId === DEFAULT_PROFILE_ID ? NORMAL_MOUSE_KEYS : nativeDefaults.length === 11 ? nativeDefaults : DEFAULT_KEYS;
  const action = persistedAction === 'disabled' ? defaults[index] : persistedAction;
  const parts = action.startsWith('combo:') ? action.slice(6).split('+') : [];
  const singleKey = parts.length ? parts.pop() : SINGLE_KEYS.includes(action) ? action : '';
  if (MODIFIER_KEYS.includes(action) || action === 'win') parts.push(action === 'win' ? 'Win' : action);
  keyDraft = { profileId: state.activeId, index, action, mode: SINGLE_KEYS.includes(action) || parts.length ? 'combo' : 'basic', modifiers: parts, singleKey, custom: Boolean(singleKey), capturing: false, disabled: persistedAction === 'disabled' };
  profileDraft = null; renderKeyEditor(); openDialog(`${BUTTONS[index]}设置`);
}
function renderKeyEditor() {
  const draft = keyDraft;
  const current = actionLabel(state.profiles.find(profile => profile.id === draft.profileId)?.keys[draft.index] ?? draft.action);
  const modifierRows = MODIFIER_KEYS.map(modifier => `<label class="modifier-row"><input type="radio" name="modifier" value="${modifier}" ${!draft.custom && draft.modifiers.length === 1 && draft.modifiers[0] === modifier ? 'checked' : ''}><i class="radio-dot" aria-hidden="true"></i><span>${modifier}</span></label>`).join('');
  const customAction = draft.custom ? shortcutAction(draft.modifiers, draft.singleKey) : null;
  const combo = `<div class="combo-options" role="radiogroup" aria-label="按键类型">${modifierRows}<div class="single-key-row"><label class="single-key-choice" title="单键或组合键"><input type="radio" name="modifier" value="" aria-label="单键或组合键" ${draft.custom ? 'checked' : ''}><i class="radio-dot" aria-hidden="true"></i></label><button type="button" class="capture-key ${draft.capturing ? 'recording' : ''}" data-action="capture-key" aria-label="自定义按键" aria-pressed="${draft.capturing}" title="点击后按下单键，或按住 Ctrl、Alt、Shift、Win 再按一个键">${draft.capturing ? '按下单键或组合键…' : customAction ? esc(actionLabel(customAction)) : '自定义按键'}</button></div></div>`;
  const basic = `<div class="basic-options" role="radiogroup" aria-label="基本功能">${Object.entries(ACTIONS).filter(([key, action]) => action.group === '基本功能' && key !== 'disabled').map(([key, action]) => `<label class="basic-option"><input type="radio" name="basic-action" value="${key}" ${draft.action === key ? 'checked' : ''}><i class="radio-dot" aria-hidden="true"></i><span>${action.label}</span></label>`).join('')}</div>`;
  dialog.className = 'key-dialog';
  dialog.innerHTML = `<form id="key-form"><header class="key-dialog-header"><h2>${BUTTONS[draft.index]}设置</h2><p>当前功能：${esc(current)}</p><button class="icon-btn" type="button" data-dismiss aria-label="关闭按键设置">${icon('close')}</button></header><div class="key-dialog-body"><div class="key-tabs" role="tablist" aria-label="按键功能类型"><button type="button" role="tab" aria-selected="${draft.mode === 'combo'}" data-key-tab="combo" class="${draft.mode === 'combo' ? 'active' : ''}">组合键</button><button type="button" role="tab" aria-selected="${draft.mode === 'basic'}" data-key-tab="basic" class="${draft.mode === 'basic' ? 'active' : ''}">基本功能</button></div><div class="key-options">${draft.mode === 'combo' ? combo : basic}</div></div><footer class="key-dialog-footer"><label class="disable-key"><input type="checkbox" id="disable-key" ${draft.disabled ? 'checked' : ''}><i class="radio-dot" aria-hidden="true"></i><span>禁用按键</span></label><div class="key-dialog-actions"><button class="button secondary" type="button" data-action="reset-key">恢复默认</button><button class="button primary" type="submit">确定</button></div></footer></form>`;
  if (dialog.open) mountToast();
}
function showProfileEditor(id = null) {
  if (!id && state.profiles.length >= 25) { notify('最多保存默认配置和 24 份自定义配置。'); return; }
  const source = state.profiles.find(profile => profile.id === id);
  profileDraft = source ? structuredClone(source) : createProfile(crypto.randomUUID(), '新建配置');
  if (!source && nativeDefaults.length === 11) profileDraft.keys = [...nativeDefaults];
  profileDraft.isNew = !source; profileDraft.pickerOpen = false; profileDraft.search = ''; profileDraft.extraProcesses = []; profileDraft.imageRequest = 0; profileDraft.imagePending = false;
  profileDraft.applicationNames ??= {}; profileDraft.applicationPaths ??= {}; profileDraft.websites ??= [];
  profileDraft.appTab = 'applications'; profileDraft.extraApplications = []; profileDraft.websiteInput = ''; profileDraft.gameRequest = 0;
  keyDraft = null; renderProfileEditor(); openDialog(source ? '编辑配置' : '新建配置');
}
async function loadApplications() {
  if (!nativeHost || applicationCatalog || catalogRequest) return;
  catalogRequest = invokeNative('list_applications');
  if (profileDraft?.pickerOpen) renderProfileEditor();
  try { applicationCatalog = await catalogRequest; }
  catch (error) { notify(`读取应用失败：${error}。仍可手动选择 EXE。`); }
  finally { catalogRequest = null; if (profileDraft?.pickerOpen && dialog.open) renderProfileEditor(); }
}
async function selectSteamGame(index) {
  const draft = profileDraft; const game = applicationCatalog?.games?.[index];
  if (!draft || !game || !nativeHost) return;
  const request = ++draft.gameRequest;
  draft.game = game; draft.gameLoading = true; draft.gameApplications = []; draft.search = ''; renderProfileEditor();
  try {
    const entries = await invokeNative('list_game_executables', { path: game.path });
    if (profileDraft !== draft || draft.gameRequest !== request) return;
    draft.gameApplications = entries.map(entry => ({ ...entry, name: game.name }));
    draft.extraApplications.push(...entries.map(entry => ({ ...entry, name: `${game.name} · ${entry.executable}` })));
  } catch (error) { if (profileDraft === draft && draft.gameRequest === request) notify(`读取游戏程序失败：${error}`); }
  finally { if (profileDraft === draft && draft.gameRequest === request) { draft.gameLoading = false; renderProfileEditor(); } }
}
function applicationEntries() {
  const draft = profileDraft;
  const entries = new Map();
  for (const entry of [...(nativeHost ? applicationCatalog?.applications ?? [] : previewApplications), ...draft.extraApplications]) {
    try {
      const executable = normalizeProcess(entry.executable), key = applicationKey(entry), existing = entries.get(key);
      entries.set(key, { ...existing, ...entry, executable, running: existing?.running === true || entry.running === true, windowTitle: entry.windowTitle || existing?.windowTitle || '', icon: entry.icon || existing?.icon || '' });
    } catch { /* Unsupported file names stay out of the selector. */ }
  }
  for (const profile of [...state.profiles.filter(p => p.id !== draft.id), draft]) {
    for (const process of profile.processes) {
      for (const path of profile.applicationPaths?.[process] || ['']) {
        const entry = { name: profile.applicationNames[process] || process.replace(/\.exe$/i, ''), executable: process, path, source: 'saved' };
        const key = applicationKey(entry); if (!entries.has(key)) entries.set(key, entry);
      }
    }
  }
  for (const process of [...(nativeHost ? [] : COMMON_PROCESSES).map(normalizeProcess), ...state.profiles.flatMap(p => p.processes), ...draft.processes, ...draft.extraProcesses]) {
    if (![...entries.values()].some(entry => entry.executable === process)) {
      const entry = { name: process.replace(/\.exe$/i, ''), executable: process, path: '', source: 'running' }; entries.set(applicationKey(entry), entry);
    }
  }
  try { const process = normalizeProcess(draft.search); if (![...entries.values()].some(entry => entry.executable === process)) entries.set(`${process}|`, { name: process, executable: process, source: 'manual' }); } catch { /* Partial search is valid. */ }
  return [...entries.values()];
}
function processOptions() {
  const draft = profileDraft;
  if (draft.appTab === 'steam' && !draft.game) {
    return (applicationCatalog?.games ?? []).map((game, index) => ({ game, index })).filter(({ game }) => game.name.toLowerCase().includes(draft.search.toLowerCase())).map(({ game, index }) => `<button type="button" class="steam-game" data-game="${index}">${icon('layers')}<span><strong>${esc(game.name)}</strong><small>${esc(game.path)}</small></span><span>选择程序 →</span></button>`).join('') || `<p class="empty-processes">${catalogRequest ? '正在读取 Steam 游戏库…' : nativeHost ? '未找到已安装的 Steam 游戏，可手动选择游戏 EXE。' : '原生应用会读取本机 Steam 游戏库。'}</p>`;
  }
  const entries = draft.game ? draft.gameApplications ?? [] : applicationEntries();
  const search = draft.search.toLowerCase();
  const filtered = entries.filter(entry => draft.appTab !== 'running' || (nativeHost ? entry.running === true : COMMON_PROCESSES.map(normalizeProcess).includes(entry.executable))).filter(entry => `${entry.name} ${entry.windowTitle ?? ''} ${entry.executable} ${entry.path ?? ''}`.toLowerCase().includes(search));
  const renderEntry = entry => {
    const process = entry.executable;
    let owner; try { owner = applicationOwner(state.profiles, draft.id, entry); } catch { return ''; }
    const safeIcon = typeof entry.icon === 'string' && entry.icon.length < 30000 && /^data:image\/png;base64,[A-Za-z0-9+/]+=*$/.test(entry.icon);
    return `<label class="process-option ${owner ? 'unavailable' : ''}"><input type="checkbox" data-process="${esc(process)}" data-application-path="${esc(entry.path || '')}" ${applicationSelected(draft, entry) ? 'checked' : ''} ${owner ? 'disabled' : ''}>${safeIcon ? `<img class="app-icon" src="${entry.icon}" alt="">` : icon('process')}<span class="app-details"><strong>${esc(draft.appTab === 'running' ? entry.windowTitle || entry.name : entry.name)}</strong><small>${esc(process)}${entry.path ? ` · ${esc(entry.path)}` : ' · 按程序名匹配'}</small></span>${owner ? `<small class="app-owner">已由「${esc(owner.name)}」使用</small>` : ''}</label>`;
  };
  if (draft.game) {
    const recommended = filtered.filter(entry => entry.recommended);
    const otherPrograms = filtered.filter(entry => !entry.recommended);
    const recommendedRows = recommended.map(renderEntry).join('');
    const otherRows = otherPrograms.map(renderEntry).join('');
    const expandOthers = search ? ' open' : '';
    if (recommended.length) {
      return `<div class="game-primary-label">推荐的游戏主程序 <span>${recommended.length} 个候选 · 通常只需选一个</span></div>${recommendedRows}${otherPrograms.length ? `<details class="game-other-programs"${expandOthers}><summary>显示辅助程序及其他 EXE（${otherPrograms.length}）</summary>${otherRows}</details>` : ''}`;
    }
    if (otherPrograms.length) {
      return `<p class="game-no-primary">没有找到明确的主程序候选，请核对文件名后再选择。</p><details class="game-other-programs" open><summary>显示其他 EXE（${otherPrograms.length}）</summary>${otherRows}</details>`;
    }
  }
  return filtered.map(renderEntry).join('') || `<div class="empty-processes">${draft.gameLoading ? '正在读取游戏程序…' : catalogRequest ? '正在读取应用…' : '没有匹配的应用，可手动选择 EXE。'}</div>`;
}
function renderProfileEditor(focusId = '') {
  if (editorComposing) return;
  const draft = profileDraft;
  const focused = dialog.contains(document.activeElement) ? document.activeElement : null;
  const selectionStart = focused?.selectionStart, selectionEnd = focused?.selectionEnd;
  focusId ||= focused?.id ?? '';
  const scroll = dialog.querySelector('.process-options')?.scrollTop ?? 0;
  dialog.className = 'profile-dialog';
  const tags = draft.processes.flatMap(process => (draft.applicationPaths[process] || ['']).map(path => `<span title="${esc(path || '按程序名匹配所有同名应用')}">${icon('process')}<span>${esc(draft.applicationNames[process] || process)}${path ? '' : ' · 程序名'}</span><button type="button" data-remove-process="${esc(process)}" data-remove-path="${esc(path)}" aria-label="移除 ${esc(process)}">${icon('close')}</button></span>`)).join('');
  const bindingHint = draft.id === DEFAULT_PROFILE_ID ? '<p class="application-hint">默认配置用于未绑定的应用和网站；不能添加绑定，请新建配置后绑定。</p>' : '';
  const websites = draft.websites.map((keyword, index) => '<span>' + icon('search') + '<span>' + esc(keyword) + '</span><button type="button" data-remove-website="' + index + '" aria-label="移除网页关键词 ' + esc(keyword) + '">' + icon('close') + '</button></span>').join('');
  const tabs = [['applications', '应用列表'], ['steam', 'Steam 游戏'], ['running', '正在运行的应用']].map(([id, label]) => '<button type="button" role="tab" aria-selected="' + (draft.appTab === id) + '" data-app-tab="' + id + '">' + label + '</button>').join('');
  const picker = draft.pickerOpen ? '<section class="process-picker"><div class="application-tabs" role="tablist" aria-label="应用来源">' + tabs + '</div><div class="process-search">' + icon('search') + '<input id="process-search" placeholder="搜索应用、窗口标题或 EXE" value="' + esc(draft.search) + '" aria-label="搜索应用"><button class="browse-process" type="button" data-action="browse-process">手动选择 EXE</button></div>' + (draft.game ? '<div class="game-heading"><button type="button" class="text-button" data-action="back-games">← 游戏库</button><strong>' + esc(draft.game.name) + '</strong><p>已按路径和文件名挑出主程序候选。先选带“推荐”标记的游戏本体；其他程序已折叠，通常一份配置只需绑定一个游戏主程序。</p></div>' : '') + (draft.appTab === 'running' ? '<p class="application-hint running-app-hint">只显示有窗口的应用，已隐藏后台服务与辅助进程。找不到时可使用应用列表或手动选择 EXE。</p>' : '') + '<div class="process-options">' + processOptions() + '</div><div class="picker-footer"><span>无需启动应用 · 可多选</span><button type="button" class="text-button" data-action="refresh-apps">刷新</button><button type="button" class="text-button" data-action="finish-process">完成</button></div>' + (applicationCatalog?.warnings?.length ? '<p class="application-hint">' + esc(applicationCatalog.warnings.join('；')) + '</p>' : '') + '</section>' : '';
  dialog.innerHTML = '<form id="profile-form"><div class="dialog-heading"><h2>' + (draft.isNew ? '新建配置' : '编辑配置') + '</h2><button type="button" class="icon-btn" data-dismiss aria-label="关闭配置编辑">' + icon('close') + '</button></div><div class="profile-editor-image ' + (draft.image ? 'custom' : '') + '"><img src="' + esc(imageSource(draft)) + '" alt="配置图片预览"><button class="image-upload" type="button" data-action="upload-image">' + icon('image') + ' 更换图片</button><input id="profile-image" type="file" accept="image/png,image/jpeg,image/webp" hidden>' + (draft.image ? '<button class="restore-image" type="button" data-action="restore-image">恢复默认图片</button>' : '') + '</div><label class="field-label" for="profile-name">配置名称</label><input class="text-input" id="profile-name" name="name" required maxlength="24" value="' + esc(draft.name) + '" autocomplete="off"><div class="process-heading"><span class="field-label">关联应用</span><button type="button" class="text-button" data-action="add-process">' + icon('plus') + ' 添加应用</button></div><div class="process-tags">' + tags + '</div>' + bindingHint + picker + '<section class="website-rules"><label class="field-label" for="website-keyword">网页标题关键词</label><div class="website-add"><input class="text-input" id="website-keyword" maxlength="80" placeholder="例如：哔哩哔哩、YouTube、在线文档" value="' + esc(draft.websiteInput) + '"><button class="button secondary" type="button" data-action="add-website">添加网站</button></div><p class="application-hint">按 Chrome、Edge、Firefox 等浏览器的前台标签页标题匹配，无需打开网站后再添加。网页规则优先；多个关键词命中时，最长的优先。标题不包含的域名无法匹配。</p><div class="process-tags">' + websites + '</div></section><div class="dialog-actions"><button class="button secondary" type="button" data-dismiss>取消</button><button class="button primary" type="submit" ' + (draft.imagePending ? 'disabled' : '') + '>' + (draft.imagePending ? '正在处理图片…' : draft.isNew ? '创建配置' : '保存') + '</button></div></form>';
  if (dialog.open) mountToast();
  const options = dialog.querySelector('.process-options'); if (options) options.scrollTop = scroll;
  if (focusId) {
    const field = dialog.querySelector('#' + focusId); field?.focus();
    if (field && field.id === focused?.id && typeof selectionStart === 'number') field.setSelectionRange(selectionStart, selectionEnd);
  }
}
function acceptProgramEntries(draft, entries) {
  if (profileDraft !== draft || !dialog.open) return;
  const rejected = [];
  for (const entry of entries) {
    try {
      Object.assign(draft, updateApplicationBinding(draft, entry, true, state.profiles));
      draft.extraApplications.push(entry);
    } catch (error) { rejected.push(error.message); }
  }
  renderProfileEditor();
  if (rejected.length) notify(rejected.join('；'));
}
async function chooseProgramFiles() {
  const draft = profileDraft;
  if (!draft || draft.choosingPrograms || document.querySelector('#process-files')) return;
  if (draft.id === DEFAULT_PROFILE_ID) { notify(DEFAULT_BINDING_MESSAGE); return; }
  if (nativeHost) {
    draft.choosingPrograms = true;
    try { acceptProgramEntries(draft, await invokeNative('choose_program_files')); }
    catch (error) { if (profileDraft === draft && dialog.open) notify(`无法选择程序：${error}`); }
    finally { draft.choosingPrograms = false; }
    return;
  }
  // Catalog and process callbacks replace the editor markup while the OS picker
  // is open. Keep this input connected outside that markup, with a bound draft.
  const input = document.createElement('input');
  input.id = 'process-files'; input.type = 'file'; input.accept = '.exe'; input.multiple = true; input.hidden = true;
  const cleanup = () => input.remove();
  input.addEventListener('cancel', cleanup, { once: true });
  input.addEventListener('change', () => {
    const files = [...input.files]; cleanup();
    if (profileDraft !== draft || !dialog.open) return;
    try {
      acceptProgramEntries(draft, files.map(file => { const executable = normalizeProcess(file.name); return { executable, name: executable.replace(/\.exe$/i, ''), path: '', source: 'manual' }; }));
    } catch (error) { notify(error.message); }
  }, { once: true });
  document.body.append(input);
  try { input.click(); } catch (error) { cleanup(); notify(`无法打开程序选择窗口：${error.message}`); }
}
async function loadProfileImage(file) {
  const draft = profileDraft; if (!file || !draft) return;
  const request = ++draft.imageRequest;
  draft.imagePending = true; renderProfileEditor();
  const isCurrent = () => profileDraft === draft && draft.imageRequest === request && dialog.open;
  try {
    if (!['image/png', 'image/jpeg', 'image/webp'].includes(file.type) || file.size > 5 * 1024 * 1024) throw new Error('请选择不超过 5 MB 的 PNG、JPEG 或 WebP 图片。');
    const bitmap = await createImageBitmap(file);
    try {
      if (!isCurrent()) return;
      if (bitmap.width * bitmap.height > 20000000) throw new Error('图片尺寸过大。');
      const scale = Math.min(1, 640 / bitmap.width, 400 / bitmap.height);
      const canvas = document.createElement('canvas'); canvas.width = Math.max(1, Math.round(bitmap.width * scale)); canvas.height = Math.max(1, Math.round(bitmap.height * scale));
      const context = canvas.getContext('2d'); context.fillStyle = '#f4f8ff'; context.fillRect(0, 0, canvas.width, canvas.height); context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
      const image = canvas.toDataURL('image/jpeg', .8);
      if (image.length > 180000) throw new Error('图片压缩后仍过大，请选择更简单的图片。');
      if (!isCurrent()) return;
      draft.image = image;
    } finally { bitmap.close(); }
  } catch (error) { if (isCurrent()) notify(error.message); }
  finally { if (isCurrent()) { draft.imagePending = false; renderProfileEditor(); } }
}
function deleteProfile(id) {
  if (id === DEFAULT_PROFILE_ID) { notify('默认配置不能删除。'); return; }
  if (state.profiles.length === 1) return;
  const profile = state.profiles.find(item => item.id === id);
  profileDraft = null; keyDraft = null; dialog.className = 'delete-dialog';
  dialog.innerHTML = `<form id="delete-form" data-id="${esc(id)}"><h2>删除「${esc(profile.name)}」？</h2><p>关联应用和网页规则也会解除绑定。</p><div class="dialog-actions"><button class="button secondary" type="button" data-dismiss>取消</button><button class="button primary" type="submit">删除</button></div></form>`;
  openDialog();
}
app.addEventListener('toggle', aboutPage.toggle, true);
app.addEventListener('click', async event => {
  const installationButton = event.target.closest('[data-installation-action]');
  if (installationButton) { await installationPage.action(installationButton.dataset.installationAction); return; }
  const hotkeyButton = event.target.closest('[data-hotkey-action]');
  if (hotkeyButton) { await globalHotkey.action(hotkeyButton.dataset.hotkeyAction); return; }
  const projectLink = event.target.closest('.about-page a');
  if (projectLink) {
    if (projectLink.dataset.aboutNoop !== undefined) { event.preventDefault(); return; }
    if (nativeHost) {
      event.preventDefault();
      const destinations = { 'mailto:2893653041@qq.com': 'email', 'https://github.com/zhixiao113': 'developer', 'https://github.com/zhixiao113/rapoo-control': 'repository', 'https://github.com/zhixiao113/rapoo-control/issues': 'issues', 'https://github.com/zhixiao113/rapoo-control/releases': 'releases', 'https://github.com/zhixiao113/rapoo-control/blob/main/LICENSE': 'license' };
      const destination = destinations[projectLink.href];
      if (destination) try { await invokeNative('open_project_link', { destination }); } catch (error) { notify('无法打开链接：' + error); }
      return;
    }
  }
  const button = event.target.closest('button'); if (!button || button.disabled) return;
  if (button.dataset.crossAction) { await crossDevices.action(button.dataset.crossAction); return; }
  if (button.dataset.aboutAction) { aboutPage.action(button.dataset.aboutAction); return; }
  if (button.dataset.skinAction) { await cursorSkins.action(button.dataset.skinAction, button.dataset.skin); return; }
  if (button.dataset.view) { navigate(button.dataset.view); return; }
  if (button.dataset.key !== undefined) { showKeyEditor(Number(button.dataset.key)); return; }
  if (button.dataset.profile) { chooseProfile(button.dataset.profile); return; }
  if (button.dataset.editProfile) { showProfileEditor(button.dataset.editProfile); return; }
  if (button.dataset.deleteProfile) { deleteProfile(button.dataset.deleteProfile); return; }
  if (button.dataset.dpi) { await setPreference('dpi', Number(button.dataset.dpi)); return; }
  if (button.dataset.polling) { await setPreference('polling', Number(button.dataset.polling)); return; }
  if (button.dataset.setting) { const key = button.dataset.setting; if (key === 'sidebarCollapsed') { sidebarAnim = state.settings.sidebarCollapsed ? 'out' : 'in'; save({ ...state, settings: { ...state.settings, [key]: !state.settings[key] } }).finally(() => { sidebarAnim = ''; }); return; } save({ ...state, settings: { ...state.settings, [key]: !state.settings[key] } }); return; }
  switch (button.dataset.action) {
    case 'new-profile': showProfileEditor(); break;
    case 'collapse': if (nativeHost) { await nativeWindow(button.getAttribute('aria-label')?.includes('关闭') ? 'close' : 'minimize'); } else { collapsed = true; render(); } break;
    case 'reopen': collapsed = false; render(); break;
    case 'expand': if (nativeHost) await nativeWindow('maximize'); else { expanded = !expanded; render(); } break;
    case 'quit': await nativeWindow('quit'); break;
  }
});
app.addEventListener('input', event => {
  if (event.target.id === 'skin-search') { if (!event.isComposing) cursorSkins.search(event.target.value); return; }
  if (event.target.id === 'dpi-range') document.querySelector('#dpi-output').textContent = event.target.value;
  if (event.target.id === 'pointer-range') {
    document.querySelector('#pointer-output').textContent = event.target.value;
    document.querySelector('.dial-needle').style.transform = `rotate(${-135 + (Number(event.target.value) - 1) / 19 * 270}deg)`;
    document.querySelectorAll('.dial-marks i').forEach((mark, index) => mark.classList.toggle('lit', index < Number(event.target.value)));
  }
});
app.addEventListener('change', async event => {
  if (event.target.id === 'battery-threshold') {
    await save({ ...state, settings: { ...state.settings, lowBatteryThreshold: Number(event.target.value) } }); return;
  }
  if (event.target.id === 'signal-threshold') {
    await save({ ...state, settings: { ...state.settings, signalThresholdPercent: Number(event.target.value) } }); return;
  }
  if (event.target.id === 'signal-duration') {
    await save({ ...state, settings: { ...state.settings, signalDurationSeconds: Number(event.target.value) } }); return;
  }
  if (event.target.id === 'skin-style') { cursorSkins.filter(event.target.value); return; }
  if (event.target.id === 'profile-select') chooseProfile(event.target.value);
  if (event.target.id === 'dpi-range') await setPreference('dpi', Number(event.target.value));
  if (event.target.id === 'pointer-range') await setPreference('pointerSpeed', Number(event.target.value));
  if (event.target.id === 'foreground-process') {
    foregroundProcess = event.target.value; const profile = profileForProcess(state, foregroundProcess);
    if (profile) void choosePreviewProfile(profile.id);
    else notify(state.settings.autoSwitch ? '此进程未关联配置。' : '自动切换已关闭。');
  }
});
app.addEventListener('keydown', event => {
  const tab = event.target.closest('.skins-tabs [role="tab"]');
  if (!tab || !['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
  event.preventDefault();
  const next = event.key === 'Home' ? 'market' : event.key === 'End' ? 'library' : tab.dataset.skinAction === 'market' ? 'library' : 'market';
  void cursorSkins.action(next);
  app.querySelector(`#skin-${next}-tab`)?.focus({ preventScroll: true });
});
dialog.addEventListener('click', event => {
  const button = event.target.closest('button'); if (!button) return;
  if (button.dataset.crossAction) { void crossDevices.action(button.dataset.crossAction); return; }
  if (button.hasAttribute('data-dismiss')) { dialog.close(); return; }
  if (button.dataset.appTab && profileDraft) { profileDraft.appTab = button.dataset.appTab; profileDraft.gameRequest++; profileDraft.game = null; profileDraft.gameLoading = false; profileDraft.search = ''; renderProfileEditor('process-search'); return; }
  if (button.hasAttribute('data-remove-website') && profileDraft) { profileDraft.websites.splice(Number(button.dataset.removeWebsite), 1); renderProfileEditor(); return; }
  if (button.hasAttribute('data-game') && profileDraft) { void selectSteamGame(Number(button.dataset.game)); return; }
  if (button.dataset.keyTab && keyDraft) { keyDraft.mode = button.dataset.keyTab; keyDraft.capturing = false; renderKeyEditor(); dialog.querySelector(`[data-key-tab="${keyDraft.mode}"]`)?.focus(); return; }
  if (button.dataset.removeProcess && profileDraft) { Object.assign(profileDraft, updateApplicationBinding(profileDraft, {executable:button.dataset.removeProcess,path:button.dataset.removePath || ''}, false)); renderProfileEditor(); return; }
  switch (button.dataset.action) {
    case 'capture-key': keyDraft.capturing = true; keyDraft.custom = true; keyDraft.modifiers = []; keyDraft.singleKey = ''; keyDraft.disabled = false; renderKeyEditor(); dialog.querySelector('.capture-key').focus(); break;
    case 'reset-key': {
      const index = keyDraft.index; const action = (keyDraft.profileId === DEFAULT_PROFILE_ID ? NORMAL_MOUSE_KEYS : nativeDefaults.length === 11 ? nativeDefaults : DEFAULT_KEYS)[index];
      const parts = action.startsWith('combo:') ? action.slice(6).split('+') : [];
      const singleKey = parts.length ? parts.pop() : SINGLE_KEYS.includes(action) ? action : '';
      if (MODIFIER_KEYS.includes(action) || action === 'win') parts.push(action === 'win' ? 'Win' : action);
      keyDraft = { profileId: keyDraft.profileId, index, action, mode: SINGLE_KEYS.includes(action) || parts.length ? 'combo' : 'basic', modifiers: parts, singleKey, custom: Boolean(singleKey), capturing: false, disabled: action === 'disabled' }; renderKeyEditor(); break;
    }
    case 'add-process': if (profileDraft.id === DEFAULT_PROFILE_ID) { notify(DEFAULT_BINDING_MESSAGE); break; } profileDraft.pickerOpen = true; renderProfileEditor('process-search'); void loadApplications(); break;
    case 'refresh-apps': applicationCatalog = null; void loadApplications(); break;
    case 'back-games': profileDraft.gameRequest++; profileDraft.game = null; profileDraft.gameLoading = false; profileDraft.search = ''; renderProfileEditor('process-search'); break;
    case 'add-website': {
      if (profileDraft.id === DEFAULT_PROFILE_ID) { notify(DEFAULT_BINDING_MESSAGE); break; }
      try {
        const keyword = normalizeWebsite(profileDraft.websiteInput);
        const owner = state.profiles.find(p => p.id !== profileDraft.id && p.websites?.includes(keyword));
        if (owner) throw new Error(`网页关键词「${keyword}」已由「${owner.name}」使用。`);
        if (!profileDraft.websites.includes(keyword)) {
          if (profileDraft.websites.length >= 32) throw new Error('每份配置最多绑定 32 个网页关键词。');
          profileDraft.websites.push(keyword);
        }
        profileDraft.websiteInput = ''; renderProfileEditor('website-keyword');
      } catch (error) { notify(error.message); }
      break;
    }
    case 'finish-process': profileDraft.pickerOpen = false; renderProfileEditor(); break;
    case 'restore-image': profileDraft.imageRequest++; profileDraft.imagePending = false; profileDraft.image = ''; renderProfileEditor(); break;
    case 'upload-image': dialog.querySelector('#profile-image').click(); break;
    case 'browse-process': chooseProgramFiles(); break;
  }
});
dialog.addEventListener('input', event => {
  if (event.target.id === 'profile-name' && profileDraft) profileDraft.name = event.target.value;
  if (event.target.id === 'process-search' && profileDraft) { profileDraft.search = event.target.value; renderProfileEditor('process-search'); }
  if (event.target.id === 'website-keyword' && profileDraft) profileDraft.websiteInput = event.target.value;
});
dialog.addEventListener('compositionstart', () => { if (profileDraft) editorComposing = true; });
dialog.addEventListener('compositionend', event => { editorComposing = false; if (profileDraft) renderProfileEditor(event.target.id); });
dialog.addEventListener('change', event => {
  if (event.target.name === 'basic-action' && keyDraft) { keyDraft.action = event.target.value; keyDraft.disabled = false; dialog.querySelector('#disable-key').checked = false; }
  if (event.target.name === 'modifier' && keyDraft) {
    keyDraft.modifiers = event.target.value ? [event.target.value] : []; keyDraft.capturing = false; keyDraft.disabled = false;
    keyDraft.singleKey = '';
    keyDraft.custom = !event.target.value;
    renderKeyEditor();
    dialog.querySelector(`[name="modifier"][value="${event.target.value}"]`)?.focus();
  }
  if (event.target.id === 'disable-key' && keyDraft) keyDraft.disabled = event.target.checked;
  if (event.target.dataset.process && profileDraft) {
    const name = event.target.dataset.process;
    const path = event.target.dataset.applicationPath || '';
    const entry = (profileDraft.game ? profileDraft.gameApplications ?? [] : applicationEntries()).find(e => e.executable === name && (e.path || '') === path);
    if (!entry) return;
    try { Object.assign(profileDraft, updateApplicationBinding(profileDraft, {...entry,name:profileDraft.game ? `${profileDraft.game.name} · ${name}` : entry.name}, event.target.checked, state.profiles)); }
    catch(error) { notify(error.message); }
    renderProfileEditor(); dialog.querySelector(`[data-process="${CSS.escape(name)}"][data-application-path="${CSS.escape(path)}"]`)?.focus();
  }
  if (event.target.id === 'profile-image') void loadProfileImage(event.target.files[0]);
});
dialog.addEventListener('keydown', event => {
  if (event.isComposing || event.keyCode === 229) return;
  if (event.key === 'Enter' && event.target.id === 'website-keyword' && profileDraft) { event.preventDefault(); dialog.querySelector('[data-action="add-website"]').click(); return; }
  if (event.key === 'Enter' && event.target.id === 'process-search') { event.preventDefault(); return; }
  if (!keyDraft?.capturing) return;
  event.preventDefault(); event.stopPropagation();
  const captured = capturedShortcut(event);
  if (captured) { Object.assign(keyDraft, captured, { custom: true, capturing: false }); renderKeyEditor(); dialog.querySelector('.capture-key').focus(); }
});
dialog.addEventListener('submit', async event => {
  event.preventDefault();
  if (event.target.id === 'key-form' && keyDraft) {
    if (!keyDraft.disabled && keyDraft.mode === 'combo' && keyDraft.custom && (keyDraft.capturing || !shortcutAction(keyDraft.modifiers, keyDraft.singleKey))) { notify('请先录入单键或组合键。'); return; }
    if (!keyDraft.disabled && keyDraft.mode === 'combo' && !keyDraft.custom && keyDraft.modifiers.length !== 1) { notify('请选择修饰键或录入自定义按键。'); return; }
    const editingProfileId = keyDraft.profileId;
    const editingActive = editingProfileId === state.activeId;
    let action = keyDraft.disabled ? 'disabled' : keyDraft.action;
    if (!keyDraft.disabled && keyDraft.mode === 'combo') action = keyDraft.custom ? shortcutAction(keyDraft.modifiers, keyDraft.singleKey) : keyDraft.modifiers[0];
    const profiles = state.profiles.map(profile => profile.id === keyDraft.profileId ? { ...profile, keys: profile.keys.map((key, index) => index === keyDraft.index ? action : key) } : profile);
    if (await save({ ...state, profiles }, nativeHost ? editingActive ? '' : '按键配置已保存，切换到该配置时应用。' : '按键设置已保存至本地预览。')) {
      if (nativeHost && editingActive) notify(nativeAppliedId === editingProfileId && state.activeId === editingProfileId ? '按键已应用并回读确认。' : '按键配置已保存；当前设备尚未完整应用该文档。');
      dialog.close();
    }
  }
  if (event.target.id === 'profile-form' && profileDraft) {
    if (profileDraft.imagePending) { notify('请等待图片处理完成。'); return; }
    const { id, name, image, processes, applicationNames, applicationPaths, websites, keys, dpi, polling, pointerSpeed } = profileDraft; const profile = { id, name: name.trim(), image, processes, applicationNames, applicationPaths, websites, keys, dpi, polling, pointerSpeed };
    const profiles = profileDraft.isNew ? [...state.profiles, profile] : state.profiles.map(item => item.id === id ? profile : item);
    if (await save({ ...state, profiles }, '配置已保存。')) dialog.close();
  }
  if (event.target.id === 'delete-form') {
    const id = event.target.dataset.id; const profiles = state.profiles.filter(profile => profile.id !== id);
    if (await save({ ...state, profiles, activeId: state.activeId === id ? profiles[0].id : state.activeId }, '配置已删除。')) dialog.close();
  }
});
dialog.addEventListener('close', () => {
  mountToast();
  editorComposing = false;
  profileDraft = null; keyDraft = null; const target = returnFocus ? app.querySelector(returnFocus) : null;
  (target || app.querySelector(`[data-view="${view}"]`))?.focus({ preventScroll: true });
});
document.addEventListener('keydown', event => {
  if (dialog.open || globalHotkey.isOpen() || event.target.closest('input, select, textarea, [contenteditable]')) return;
  if (event.altKey && !event.ctrlKey && !event.metaKey && /^[1-3]$/.test(event.key)) {
    const profile = state.profiles[Number(event.key) - 1]; if (profile) { event.preventDefault(); chooseProfile(profile.id); }
  }
});
app.addEventListener('compositionend', event => { if (event.target.id === 'skin-search') cursorSkins.search(event.target.value); });
app.addEventListener('error', event => { if (event.target.dataset?.skinPreview) cursorSkins.previewFailed(event.target.dataset.skinPreview); }, true);
render();
if (view === 'skins') { cursorSkins.observe(); void cursorSkins.enter(); }
if (view === 'settings' && !nativeHost) void globalHotkey.enter();
if (storageWarning) notify(storageWarning);

async function nativeWindow(action) {
  try { await invokeNative('window_action', { action }); } catch (error) { notify(`窗口操作失败：${error}`); }
}
async function setPreference(field, value) {
  const profileId = state.activeId;
  if (!nativeHost) { await save(setProfilePreference(state, profileId, field, value)); return; }
  if (!nativeReady || nativeBusy) { notify('设备操作处理中，请稍候。'); render(); return; }
  setBusy(true);
  try {
    adoptNativeView(await invokeNative('set_profile_preference', { profileId, revision: nativeRevision, field, value }), false);
    render(); notify('已应用并回读确认。');
  } catch (error) {
    try { acceptSnapshot(await invokeNative('read_snapshot'), false); adoptNativeView(await invokeNative('load_state'), false); } catch { /* Error is shown below; no success is claimed. */ }
    render(); notify(`设置未完成：${error}`);
  }
  finally { setBusy(false); }
}
function applyRateSnapshot(snapshot) {
  if (!snapshot || typeof snapshot !== 'object') return;
  const previousAnomalies = JSON.stringify(pollingSnapshot?.anomalies || []);
  pollingSnapshot = snapshot;
  if (view !== 'rate' || collapsed) return;
  const live = Number(snapshot.currentHz) || 0;
  const connected = snapshot.connected !== false;
  const moving = snapshot.moving === true;
  const setText = (selector, text) => { const el = app.querySelector(selector); if (el) el.textContent = text; };
  setText('.metric-live output', nativeHost && connected ? String(live) : '--');
  const badges = app.querySelectorAll('.chart-heading .live-badge');
  badges.forEach(b => { b.textContent = moving ? '实时' : '待机'; b.classList.toggle('active', moving); });
  setText('.chart-live', nativeHost && connected ? String(live) : '--');
  const headerBadge = app.querySelector('.page-header .live-badge');
  if (headerBadge) {
    headerBadge.textContent = connected ? (moving ? '后台监控中' : '等待鼠标移动') : '设备未连接';
    headerBadge.classList.toggle('active', moving && connected);
  }
  const pollingPill = app.querySelector('.rate-pill');
  if (pollingPill) pollingPill.textContent = (Number(snapshot.polling) || state.polling) + ' Hz 档位';
  const samples = Array.isArray(snapshot.samples) ? snapshot.samples : [];
  const polling = Number(snapshot.polling) || state.polling;
  const chart = app.querySelector('.rate-chart');
  if (chart) {
    const min = Math.round(polling * .75), max = Math.round(polling * 1.15);
    chart.querySelectorAll('[data-ratio]').forEach(el => {
      const value = Math.round(polling * Number(el.dataset.ratio));
      const y = 18 + (max - value) / (max - min) * 296;
      if (el.tagName.toLowerCase() === 'text') { el.textContent = String(value); el.setAttribute('y', String(y + 4)); }
      else { el.setAttribute('y1', String(y)); el.setAttribute('y2', String(y)); }
    });
  }
  if (chart) {
    chart.querySelectorAll('.chart-trace').forEach(trace => trace.remove());
  }
  if (chart && connected && samples.length > 1) {
    const min = Math.round(polling * 0.75);
    const max = Math.round(polling * 1.15);
    const newestAt = Date.now();
    pollingRateSegments(samples, polling, newestAt).forEach(points => {
      const trace = document.createElementNS('http://www.w3.org/2000/svg', 'polyline');
      trace.setAttribute('class', 'chart-trace');
      trace.setAttribute('points', points);
      chart.appendChild(trace);
    });
  }
  const anomalies = Array.isArray(snapshot.anomalies) ? snapshot.anomalies : [];
  if (JSON.stringify(anomalies) !== previousAnomalies) {
    const card = app.querySelector('.event-card');
    if (card) card.outerHTML = '<section class="surface event-card"><div class="card-heading"><h2>' + icon('clock') + ' 异常间隔记录</h2><small>最近 ' + anomalies.length + ' 次</small></div>' + (anomalies.slice(-5).map((a) => {
      const time = new Date(Number(a.atMs) || Date.now()).toLocaleTimeString('zh-CN', { hour12: false });
      return '<div class="event-row"><span>' + time + '</span><span>' + (Number(a.minimumHz) || 0) + ' Hz</span><span>' + (Number(a.maximumIntervalMs) || 0) + ' ms</span><span>' + Math.round((Number(a.durationMs) || 0) / 1000) + ' 秒</span><span class="event-recovered">' + (a.active ? '进行中' : a.recovered === false ? '监测中断' : '已恢复') + '</span></div>';
    }).join('') || '<p class="empty-hint">暂无异常间隔记录。</p>') + '<p class="event-note">按移动输入的异常低频率与间隔估算，不等同于 USB 物理丢包；静止或休眠不计入。</p></section>';
    setText('.metric .event-count', String(anomalies.length));
  }
  const metricOutputs = app.querySelectorAll('.metric-grid .metric output');
  if (metricOutputs.length >= 4) {
    metricOutputs[1].textContent = snapshot.fluctuationHz ? '±' + Math.round(Number(snapshot.fluctuationHz) / 2) : '--';
    metricOutputs[2].textContent = snapshot.peakHz ? String(snapshot.peakHz) : '--';
    metricOutputs[3].textContent = String(anomalies.length);
  }
}
function acceptSnapshot(snapshot, syncPreferences = true) {
  if (snapshot.revision != null && snapshot.revision < nativeRevision) return;
  nativeSnapshot = snapshot; nativeMessage = snapshot.message;
  if (Object.hasOwn(snapshot, 'applied_id')) nativeAppliedId = snapshot.applied_id;
  if (snapshot.default_keys?.length === 11) nativeDefaults = [...snapshot.default_keys];
  render();
  if (nativeReady && !nativeBusy && snapshot.revision > nativeRevision) void invokeNative('load_state').then(queueNativeView).catch(error => notify(`同步状态失败：${error}`));
}
function adoptNativeView(view, repaint = true) {
  if (!view?.ui || view.revision < nativeRevision) return;
  if (!Number.isSafeInteger(view.revision)) throw new Error('原生配置版本无效');
  nativeRevision = view.revision; nativeAppliedId = view.applied_id;
  profileLocked = view.profile_locked === true;
  if (view.binding_status && (!bindingStatus || view.binding_status.sequence >= bindingStatus.sequence)) bindingStatus = view.binding_status;
  if (Object.hasOwn(view, 'connection')) nativeSnapshot = { ...(nativeSnapshot || {}), connection: view.connection, battery: view.battery ?? null };
  state = validateState(view.ui);
  if (view.default_keys?.length === 11) nativeDefaults = [...view.default_keys];
  if (repaint) render();
}
function queueNativeView(view) {
  if (nativeBusy) {
    if (!pendingNativeView || view.revision >= pendingNativeView.revision) pendingNativeView = view;
  } else adoptNativeView(view);
}
async function startNative() {
  try {
    if (window.__TAURI__.event?.listen) {
      await window.__TAURI__.event.listen('update-status', event => aboutPage.accept(event.payload));
      await window.__TAURI__.event.listen('device-snapshot', event => acceptSnapshot(event.payload));
      await window.__TAURI__.event.listen('state-changed', event => queueNativeView(event.payload));
      await window.__TAURI__.event.listen('native-error', event => notify(String(event.payload)));
      await window.__TAURI__.event.listen('binding-status', event => {
        if (bindingStatus && event.payload.sequence <= bindingStatus.sequence) return;
        bindingStatus = event.payload; const panel = app.querySelector('.binding-overview'); if (panel) panel.outerHTML = bindingOverview();
      });
      await window.__TAURI__.event.listen('polling-rate', event => applyRateSnapshot(event.payload));
    }
    const stored = await invokeNative('load_state');
    if (stored?.ui) adoptNativeView(stored);
    if (stored?.default_keys?.length === 11) nativeDefaults = [...stored.default_keys];
    const snapshot = await invokeNative('read_snapshot');
    acceptSnapshot(snapshot);
    try { applyRateSnapshot(await invokeNative('polling_rate_snapshot')); } catch { /* Telemetry may not start on this machine. */ }
    if (!stored?.ui) {
      if (!hadStoredState && snapshot.connected && snapshot.actions?.length === 11) {
        state.profiles = state.profiles.map(profile => ({ ...profile, keys: [...snapshot.actions] }));
      }
      adoptNativeView(await invokeNative('initialize_state', { ui: state }));
    }
    adoptNativeView(await invokeNative('load_state'));
    nativeReady = true; render();
    if (view === 'cross') void crossDevices.enter();
    if (view === 'settings') { void globalHotkey.enter(); void installationPage.enter(); }
    if (!snapshot.connected) notify(snapshot.message);
  } catch (error) {
    nativeMessage = `初始化失败：${error}`; nativeReady = true; render(); notify(nativeMessage);
  }
}
if (nativeHost) { void startNative(); if (view === 'about') void aboutPage.enter(); }
