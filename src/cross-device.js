const homeHint = '鼠标若在手机上，拔掉手机的接收器即可回到本机。双向切回需后续验证。';

function ready(snapshot) {
  return snapshot?.connected === true && snapshot?.connection === 'radio';
}

export function createCrossDevices({ native, snapshot, icon, repaint, notify, sendOther, checkLocal, legacyApi }) {
  let busy = '';
  let message = '';
  let demoSide = 'local';
  let legacyPending = false;
  let legacyError = false;

  async function enter() {
    if (!native || !legacyApi) return;
    try {
      legacyPending = await legacyApi.pending();
      legacyError = false;
    } catch {
      legacyPending = false;
      legacyError = true;
    }
    repaint();
  }

  function render() {
    const connected = ready(snapshot());
    const blocked = native && !connected;
    const active = native ? (connected ? 'local' : '') : demoSide;
    const fallback = blocked && ['bluetooth', 'wired'].includes(snapshot()?.connection)
      ? '请先使用 2.4G 接收器连接 MT760。'
      : blocked ? homeHint
        : native ? '点击另一台电脑，将鼠标交给另一只接收器。' : '这是界面预览，不会控制鼠标。';
    const card = (key, title, subtitle, graphic) => {
      const isLocal = key === 'local';
      const chip = key === active ? (native ? '本机已连接' : '当前控制 · 演示') : isLocal
        ? '检查本机连接' : blocked ? '需先连接本机' : '点击切换';
      return `<button type="button" data-cross-action="${key}" class="cross-pc ${key === active ? 'cross-active' : ''}"
        ${busy || (blocked && !isLocal) ? 'disabled' : ''}>
        <span class="cross-pc-head"><span class="cross-icon">${icon(graphic)}</span>
        <span><strong>${title}</strong><small>${subtitle}</small></span></span>
        <span class="cross-pc-foot"><span>${icon('receiver')} 接收器 ${isLocal ? 'A' : 'B'}</span>
        <span class="cross-chip">${chip}</span></span></button>`;
    };
    const line = active === 'local' ? 'cross-line-A' : active === 'other' ? 'cross-line-B' : '';
    return `<section class="cross-page">
      <header class="page-header cross-heading"><div><h1>跨设备</h1><p>本机接收器为 A，第二只接收器为 B，无需设置。</p></div></header>
      <section class="surface cross-panel">
        <header class="cross-title"><h2>选择设备</h2><span class="cross-chip">${native ? '2.4G' : '演示'}</span></header>
        <div class="cross-topology ${line}">
          ${card('local','本机','此 Windows 电脑','process')}
          <div class="cross-mouse"><div><img src="./assets/mt760-silver.png" alt="银色 MT760 鼠标"></div><b>MT760</b><span>2.4G 双接收器</span></div>
          ${card('other','另一台电脑','接收器 B 可接电脑或手机','laptop')}
        </div>
        <div class="cross-hint"><p role="status">${busy === 'other' ? '正在向另一台设备发送切换指令…' :
          busy === 'local' ? '正在检查本机连接…' : (blocked ? fallback : message || fallback)}</p></div>
      </section>
      ${legacyPending ? `<section class="surface cross-legacy"><div><strong>恢复旧版改过的鼠标按键</strong>
        <p>旧测试版改过一个底部按键。把鼠标连回原电脑后，可一次性恢复原设置。</p></div>
        <button type="button" class="button secondary" data-cross-action="restore"
          ${busy || !connected ? 'disabled' : ''}>恢复原设置</button></section>` : ''}
      ${legacyError ? '<p class="cross-legacy">旧按键备份无法读取，未自动改动鼠标。</p>' : ''}
    </section>`;
  }

  async function action(key) {
    if (busy || !['local','other','restore'].includes(key)) return;
    if (!native) {
      if (key === 'local' || key === 'other') {
        demoSide = key;
        repaint();
      }
      return;
    }
    if (key === 'other' && !ready(snapshot())) return;
    if (key === 'restore' && !(legacyPending && ready(snapshot()))) return;
    busy = key;
    message = '';
    repaint();
    try {
      if (key === 'local') {
        message = await checkLocal() ? '鼠标已经在本机，不用再切换。' : homeHint;
      } else if (key === 'other') {
        await sendOther();
        message = '已发出切换指令。请移动鼠标，确认另一台设备的光标有反应。';
      } else {
        await legacyApi.restore();
        legacyPending = false;
        notify('原按键已恢复。');
      }
    } catch (error) {
      notify(typeof error === 'string' ? error : error?.message || '设备没有响应，请检查接收器。');
    } finally {
      busy = '';
      repaint();
    }
  }

  return { render, action, enter };
}
