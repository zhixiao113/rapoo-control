import { capturedShortcut, shortcutAction } from './key-capture.js';
const STORAGE = 'rapoo-control:lock-hotkey';
const escape = value => String(value).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
export function lockShortcut(event) {
  const captured = capturedShortcut(event);
  if (!captured) return { value: null, error: '' };
  const { modifiers, singleKey } = captured;
  if (!modifiers.some(m => ['Ctrl', 'Alt', 'Win'].includes(m))) return { value: null, error: '请至少按住 Ctrl、Alt 或 Win，再按目标键。' };
  if (singleKey === 'F12' || modifiers.includes('Win') && ['L', 'U'].includes(singleKey) || modifiers.includes('Ctrl') && modifiers.includes('Alt') && singleKey === 'Delete') return { value: null, error: '该组合由 Windows 保留，请选择其他快捷键。' };
  return { value: shortcutAction(modifiers, singleKey).slice(6), error: '' };
}
export function createGlobalHotkey({ native, invoke, repaint, notify, ready }) {
  let status = { shortcut: null, registered: false, message: '', revision: 0 };
  let loaded = !native, loading = false, busy = false, editor = null, draft = null, returnFocus = null;
  if (!native) { try { status.shortcut = JSON.parse(localStorage.getItem(STORAGE)); } catch { /* Preview preference is optional. */ } }
  function accept(next) { if (next && next.revision >= status.revision) { status = next; loaded = true; } }
  function render(locked) {
    const unavailable = !loaded || !ready();
    return `<section class="surface settings-card hotkey-card" aria-labelledby="hotkey-heading"><h2 id="hotkey-heading">全局快捷键</h2><div class="hotkey-setting"><div><h3>锁定／解除自动切换</h3><p>按一次锁定当前配置，再按一次恢复自动切换；与托盘同步。</p><span class="hotkey-state">${locked ? '当前配置已锁定' : '当前配置未锁定'} · 重启后解除锁定</span></div><div class="hotkey-controls"><button class="hotkey-binding" data-hotkey-action="edit" ${unavailable || busy ? 'disabled' : ''} aria-label="设置锁定快捷键">${escape(status.shortcut || (unavailable ? '读取中…' : '未设置'))}</button><button class="text-button" data-hotkey-action="clear" ${unavailable || busy || !status.shortcut ? 'disabled' : ''}>清除</button></div></div><p class="hotkey-feedback" role="status">${escape(status.message || (native ? status.shortcut && status.registered ? '后台运行时同样有效。' : '点击“未设置”录入组合键。' : '浏览器仅预览，快捷键在 Windows 客户端全局生效。'))}</p></section>`;
  }
  async function enter() {
    if (!native || loading) return;
    loading = true;
    try { accept(await invoke('lock_hotkey_status')); }
    catch (error) { status.message = `快捷键暂不可用：${error}`; }
    finally { loading = false; repaint(); }
  }
  async function capture(active) { if (native) await invoke('lock_hotkey_capture', { active }); }
  async function save(value) {
    busy = true; repaint();
    try {
      if (native) accept(await invoke('set_lock_hotkey', { shortcut: value, revision: status.revision }));
      else { localStorage.setItem(STORAGE, JSON.stringify(value)); status = { shortcut: value, registered: false, message: '', revision: status.revision + 1 }; }
      notify(value ? '锁定快捷键已保存。' : '锁定快捷键已清除。'); return true;
    } catch (error) {
      const message = String(error);
      if (native) { try { accept(await invoke('lock_hotkey_status')); } catch { /* Keep the last confirmed binding. */ } }
      if (editor) editor.querySelector('[data-hotkey-error]').textContent = message;
      else notify(`快捷键未更改：${message}`);
      return false;
    } finally { busy = false; repaint(); }
  }
  async function close() {
    if (!editor || busy) return;
    const current = editor; editor = null;
    current.close(); current.remove();
    try { await capture(false); } catch (error) { notify(`结束录入失败：${error}`); }
    (returnFocus?.isConnected ? returnFocus : document.querySelector('[data-hotkey-action="edit"]'))?.focus();
  }
  async function edit() {
    if (editor || busy || !ready() || !loaded) return;
    busy = true; returnFocus = document.activeElement;
    try { await capture(true); }
    catch (error) { notify(`无法录入快捷键：${error}`); return; }
    finally { busy = false; }
    draft = null;
    editor = document.createElement('dialog'); editor.className = 'hotkey-dialog';
    editor.setAttribute('aria-labelledby', 'hotkey-dialog-title');
    editor.innerHTML = `<h2 id="hotkey-dialog-title">锁定／解除自动切换</h2><p>按住 Ctrl、Alt 或 Win，再按目标键，例如 Ctrl + Alt + F8。</p><button type="button" class="hotkey-recording" autofocus>请按下组合键</button><p class="hotkey-error" data-hotkey-error role="alert"></p><div class="dialog-actions"><button type="button" class="button secondary" data-hotkey-cancel>取消</button><button type="button" class="button" data-hotkey-save disabled>保存</button></div>`;
    editor.addEventListener('cancel', event => { event.preventDefault(); void close(); });
    editor.querySelector('[data-hotkey-cancel]').addEventListener('click', () => { void close(); });
    editor.querySelector('[data-hotkey-save]').addEventListener('click', async () => {
      if (!draft || busy) return;
      editor.querySelector('[data-hotkey-save]').disabled = true;
      if (await save(draft)) await close();
      else if (editor) editor.querySelector('[data-hotkey-save]').disabled = false;
    });
    editor.addEventListener('keydown', event => {
      if (busy || event.isComposing || event.keyCode === 229) return;
      if (event.key === 'Escape' && !event.ctrlKey && !event.altKey && !event.metaKey) { event.preventDefault(); void close(); return; }
      if (event.key === 'Tab' && !event.ctrlKey && !event.altKey && !event.metaKey) return;
      if (['Space', 'Enter'].includes(event.code) && !event.ctrlKey && !event.altKey && !event.metaKey && event.target.matches('[data-hotkey-save], [data-hotkey-cancel]')) return;
      event.preventDefault(); event.stopPropagation();
      const captured = lockShortcut(event);
      if (captured.error) {
        draft = null;
        editor.querySelector('[data-hotkey-error]').textContent = captured.error;
        editor.querySelector('[data-hotkey-save]').disabled = true;
      }
      if (!captured.value) return;
      draft = captured.value; editor.querySelector('.hotkey-recording').textContent = draft.replaceAll('+', ' + ');
      editor.querySelector('[data-hotkey-error]').textContent = '';
      editor.querySelector('[data-hotkey-save]').disabled = false;
    });
    document.body.append(editor); editor.showModal();
  }
  return { render, enter, isOpen: () => Boolean(editor), action: async type => {
    if (type === 'edit') await edit();
    if (type === 'clear' && !busy && ready() && status.shortcut) await save(null);
  } };
}
