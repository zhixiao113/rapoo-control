const escape = value => String(value ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
export function createInstallation({ native, invoke, repaint, notify, ready }) {
  let status = null, pending = false, message = '';
  async function enter() {
    if (!native || pending) return;
    pending = true;
    try { status = await invoke('installation_status'); message = ''; }
    catch (error) { message = `安装信息暂不可用：${error}`; }
    finally { pending = false; repaint(); }
  }
  function render() {
    const disabled = !native || !status || pending || !ready();
    return `<section class="surface settings-card installation-card" aria-labelledby="installation-heading"><h2 id="installation-heading">安装与启动</h2><div class="installation-mode">${native ? status ? status.installed ? '已安装 · 统一入口' : '免安装运行' : '正在读取安装信息…' : 'Windows 安装版'}</div><p>安装版统一桌面、开始菜单和开机启动入口，在线更新始终替换同一程序。</p>${status ? `<dl><dt>当前程序</dt><dd>${escape(status.currentPath)}</dd><dt>${status.hasInstalled ? '安装入口' : '建议位置'}</dt><dd>${escape(status.installPath)}</dd><dt>WebView2</dt><dd>${escape(status.webviewVersion || '未检测到')}</dd></dl>` : ''}<div class="installation-actions"><button class="button" data-installation-action="${status?.installed ? 'repair' : 'installer'}" ${disabled ? 'disabled' : ''}>${status?.installed ? '修复启动入口' : '获取安装版'}</button>${status?.installed ? `<button class="button secondary" data-installation-action="installer" ${disabled ? 'disabled' : ''}>更改安装位置</button>` : ''}<button class="button secondary" data-installation-action="folder" ${disabled ? 'disabled' : ''}>打开程序目录</button></div><p class="installation-feedback" role="status">${escape(message || (status?.installed ? '修复会重建桌面与开始菜单快捷方式，并按当前开机启动开关同步入口。' : '安装向导可选择安装位置；配置、快捷键和指针皮肤保留。获取安装版会在浏览器下载安装包。'))}</p></section>`;
  }
  async function action(name) {
    if (!native || pending || !ready() || !status) return;
    pending = true; message = ''; repaint();
    try {
      status = await invoke('installation_action', { action: name });
      if (name === 'repair') message = '启动入口已修复，开机启动保持当前开关设置。';
      if (name === 'installer') message = '已在浏览器打开安装包下载；下载后运行安装器，可选择安装位置，按提示完成安装。';
      if (message) notify(message);
    } catch (error) { message = `操作未完成：${error}`; }
    finally { pending = false; repaint(); }
  }
  return { enter, render, action };
}
