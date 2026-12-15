const repository = 'https://github.com/zhixiao113/rapoo-control';
export const projectWebsite = 'https://zhixiao113.github.io/rapoo-control/';
const escapeHTML = value => String(value).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const symbols = {
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v6m0-10v1"/>',
  refresh: '<path d="M20 7v5h-5M4 17v-5h5"/><path d="M6 7a7 7 0 0 1 12-1l2 3M4 15l2 3a7 7 0 0 0 12-1"/>',
  code: '<path d="m8 7-5 5 5 5m8-10 5 5-5 5M14 4l-4 16"/>',
  external: '<path d="M14 3h7v7m0-7L10 14M10 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-5"/>',
  arrow: '<path d="m7 10 5 5 5-5"/>',
  message: '<path d="M21 11a9 9 0 0 1-9 9H4l-2 2V11a9 9 0 0 1 19 0Z"/><path d="M7 11h.01M12 11h.01M17 11h.01"/>',
  shield: '<path d="m12 2 8 4v6c0 5-8 10-8 10S4 17 4 12V6Z"/><path d="m8 12 3 3 5-6"/>',
  windows: '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8m-4-4v4"/>',
  rocket: '<path d="M10 14c-2-4 1-9 10-11 0 9-5 12-9 10M9 8H5l-3 5h6m8 2v4l-5 3v-6M7 16l-3 4"/><circle cx="15" cy="8" r="1.5"/>',
};
export const aboutIcon = name => `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${symbols[name] || symbols.info}</svg>`;
const externalLink = (url, label, symbol = 'external', className = '') => `<a class="${className}" href="${url}" target="_blank" rel="noopener noreferrer">${aboutIcon(symbol)}<span>${label}</span></a>`;
const questions = [
  ['如何避免打开旧版本？', '推荐通过软件设置中的“安装与启动”获取安装版，安装后使用桌面或开始菜单入口。安装版的开机启动与在线更新指向安装向导选择的同一目录；其他目录的旧 EXE 不会自动删除。v0.3.51 起的副本可转到同版本或更新的安装版，自选安装目录需使用 v0.3.52 或更新版本，更早副本请先在线升级。'],
  ['关闭设置窗口后，鼠标配置还会生效吗？', '会。按键设置会写入鼠标，退出客户端后仍然生效。关闭设置窗口时，原生托盘后台可继续运行，负责应用自动切换和电量刷新；从托盘退出后，自动切换会停止。'],
  ['支持哪些设备和连接方式？', '目前适配雷柏 MT760。按键、DPI 和报告率设置需要使用 2.4G 接收器；蓝牙提供连接识别与电量读取，读取不到时显示 --%。其他型号和连接方式的配置写入尚未适配。'],
  ['任务栏电量显示 --% 怎么办？', '这表示暂未读到有效电量。请确认鼠标已唤醒且连接正常，并退出可能占用接收器的原厂驱动。后台会继续尝试刷新；持续无法读取时，可通过邮箱 2893653041@qq.com 反馈连接方式和软件版本。'],
  ['如何让不同应用自动切换配置？', '新建配置后，在编辑页面添加应用或网页标题关键词，再在软件设置中开启自动切换。按键、DPI、报告率和 Windows 指针速度会随配置一起切换；未匹配的应用使用默认配置。'],
  ['更新会保留我的配置和指针皮肤吗？', '会保留。配置与已下载的皮肤保存在应用数据目录，与程序文件分开存放。在此页面检查并下载更新，安装时由客户端自动退出、替换程序并重新启动。'],
];
// Direct runtime dependencies only; versions match Cargo.lock. This is not a
// complete transitive dependency inventory or a change to upstream licenses.
const dependencies = [
  ['应用框架与数据', [['Tauri', '2.12.3', 'MIT / Apache-2.0'], ['Serde', '1.0.229', 'MIT / Apache-2.0'], ['serde_json', '1.0.154', 'MIT / Apache-2.0']]],
  ['系统与图形', [['windows-rs', '0.62.2', 'MIT / Apache-2.0'], ['resvg', '0.48.1', 'MIT / Apache-2.0'], ['image', '0.25.10', 'MIT / Apache-2.0']]],
  ['压缩与校验', [['flate2', '1.1.10', 'MIT / Apache-2.0'], ['crc32fast', '1.5.2', 'MIT / Apache-2.0'], ['sha2', '0.10.9', 'MIT / Apache-2.0']]],
];

export function createAboutPage({ repaint, native = false, invoke, canInstall = () => true }) {
  let channel = 'stable';
  let updateMessage = '';
  let status = null;
  let pending = false;
  let installationConfirmed = false;
  let lastSequence = -1;
  function accept(next) {
    if (!next || !Number.isSafeInteger(next.sequence) || next.sequence < lastSequence) return;
    lastSequence = next.sequence;
    status = next; channel = next.channel; updateMessage = ''; installationConfirmed = false;
    repaint();
  }
  async function enter() {
    if (!native || pending) return;
    try { accept(await invoke('update_status')); } catch (error) { updateMessage = `无法读取更新状态：${error}`; repaint(); }
  }
  const opened = new Set(['faq-0', 'license-0']);
  const disclosure = (id, title, body, extra = '') => `<details class="about-disclosure" data-about-disclosure="${id}" ${opened.has(id) ? 'open' : ''}><summary><span>${title}</span>${extra}${aboutIcon('arrow')}</summary>${body}</details>`;
  function render(version) {
    const busy = pending || ['checking', 'downloading', 'installing'].includes(status?.phase);
    const percent = status?.total ? Math.min(100, Math.round(status.received / status.total * 100)) : 0;
    const disabled = busy ? 'disabled' : '';
    let primary = `<button class="about-check-button" data-about-action="check" ${disabled}>${aboutIcon('refresh')} ${status?.phase === 'checking' ? '正在检查…' : '检查更新'}</button>`;
    if (status?.canInstall) primary = `<button class="about-check-button" data-about-action="${installationConfirmed ? 'install' : 'confirm-install'}" ${disabled}>${aboutIcon('refresh')} ${installationConfirmed ? '确认安装并重启' : '安装并重启'}</button><button class="about-update-link" data-about-action="check" ${disabled}>重新检查</button>`;
    else if (status?.phase === 'downloading') primary = `<div class="about-download-progress" role="progressbar" aria-label="更新下载进度" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${percent}"><span style="width:${percent}%"></span></div><button class="about-update-link" data-about-action="cancel">取消下载 · ${percent}%</button>`;
    else if (status?.canDownload) primary = `<button class="about-check-button" data-about-action="download" ${disabled}>${aboutIcon('refresh')} 下载 v${escapeHTML(status.latestVersion)}</button><button class="about-update-link" data-about-action="check" ${disabled}>重新检查</button>`;
    return `<div class="about-page">
      <header class="about-page-heading"><h1>关于</h1><span>Rapoo Control · 为 MT760 而设计</span></header>
      <section class="about-hero about-panel" aria-label="软件信息与更新">
        <div class="about-product">
          <div class="about-product-brand"><img src="./assets/app-icon.svg" alt=""><div><span class="about-eyebrow">YOUR MOUSE. YOUR WAY.</span><h2>Rapoo Control<span class="about-brand-dot">.</span></h2></div></div>
          <p class="about-product-description">为雷柏 MT760 打造的第三方控制客户端。<br>让每一次点击，都按你的习惯发生。</p>
          <div class="about-project-links">${externalLink(repository, '开源仓库', 'code', 'about-link-primary')}${externalLink(`${repository}/issues`, '问题反馈', 'message')}</div>
          <div class="about-device-info"><span class="about-symbol">${aboutIcon('windows')}</span><div><small>适配设备</small><strong>Rapoo MT760</strong></div><span class="about-device-separator"></span><div><small>配置连接</small><strong>2.4G 接收器</strong></div><span class="about-device-tag">MT760</span></div>
          <div class="about-facts"><span>${aboutIcon('shield')} MIT License</span><span>${aboutIcon('windows')} Windows 10 / 11</span><span>${aboutIcon('rocket')} 原生后台</span></div>
        </div>
        <div class="about-updates">
          <div class="about-section-title">${aboutIcon('refresh')}<div><h3>软件更新</h3><p>让每一次使用，更进一步</p></div><span class="about-preview-tag">${native ? 'GitHub Releases' : '浏览器预览'}</span></div>
          <div class="about-version-grid"><div><span>当前版本</span><strong>v${escapeHTML(status?.currentVersion || version)}</strong></div><div><span>最新版本</span><strong class="${status?.latestVersion ? '' : 'about-version-pending'}">${status?.latestVersion ? `v${escapeHTML(status.latestVersion)}` : '尚未检查'}</strong></div></div>
          <div class="about-channel" role="group" aria-label="更新通道"><button id="about-stable" data-about-action="stable" aria-pressed="${channel === 'stable'}" ${disabled}>正式版</button><button id="about-prerelease" data-about-action="prerelease" aria-pressed="${channel === 'prerelease'}" ${disabled}>预发布</button></div>
          <p class="about-update-status" role="status">${escapeHTML(updateMessage || status?.message || (channel === 'stable' ? '日常使用，推荐选择正式版。' : '提前体验新功能，可能仍有待完善之处。'))}</p>
          ${primary}
          <button class="about-update-link" data-about-action="changelog">${aboutIcon('rocket')} 查看更新日志</button>
          ${externalLink(`${repository}/releases`, '打开发布页面', 'external', 'about-update-link')}
        </div>
      </section>
      ${opened.has('changelog') ? '<section class="about-panel about-changelog"><h3>更新日志</h3><p class="about-release-notes">' + escapeHTML(status?.notes || '检查更新后可在这里查看发布说明。') + '</p>' + externalLink(`${repository}/releases`, '查看已发布版本', 'external') + '</section>' : ''}
      <div class="about-support-grid">
        <section class="about-panel about-faq" aria-label="常见问题解答"><h3 class="about-card-heading">${aboutIcon('message')} 常见问题解答</h3>${questions.map(([title, body], i) => disclosure(`faq-${i}`, title, `<p>${body}</p>`)).join('')}</section>
        <section class="about-panel about-contact" aria-label="开发者与联系"><h3 class="about-card-heading">${aboutIcon('rocket')} 开发者与联系</h3><div class="about-developer"><span class="about-developer-avatar"><img src="./assets/developer-avatar.jpg" alt=""><span></span></span><div><strong>zhixiao</strong><span>Rapoo Control 开发者</span></div><span class="about-author-label">作者</span></div><div class="about-contact-links">
          ${externalLink('mailto:2893653041@qq.com', '<strong>邮箱</strong><small>2893653041@qq.com</small>', 'message')}
          ${externalLink(projectWebsite, '<strong>官网</strong><small>下载与更新</small>')}
          ${externalLink(repository, '<strong>开源仓库</strong><small>zhixiao113 / rapoo-control</small>', 'code')}
        </div><p class="about-contact-note">反馈时附上版本号与连接方式，<br>可以帮助更快定位问题。</p></section>
      </div>
      <section class="about-panel about-licenses" aria-label="开源声明"><div class="about-license-heading"><h3 class="about-card-heading">${aboutIcon('shield')} 开源声明</h3><a href="${repository}/blob/main/LICENSE" target="_blank" rel="noopener noreferrer" class="about-license-badge">${aboutIcon('shield')} 本项目采用 MIT 许可</a></div><p class="about-license-intro">Rapoo Control 使用以下开源组件，各组件保留其原有版权与许可。以下列出主要直接依赖，完整依赖与许可请查阅项目源码及对应组件。</p>
        ${dependencies.map(([title, rows], i) => disclosure(`license-${i}`, title, `<div class="about-dependency-grid">${rows.map(([name, version, license]) => `<div><span>${name}</span><small>${version}</small><b>${license}</b></div>`).join('')}</div>`, `<small>${rows.length}</small>`)).join('')}
        <div class="about-skin-license">指针皮肤由各自作者发布，适用各自许可。作者、来源与许可链接在“指针皮肤”页面单独标注。</div><div class="about-license-footer">${externalLink(repository, '查看本项目源代码', 'code')}</div>
      </section>
      <footer class="about-footer">Rapoo Control<span>独立第三方客户端 · 与雷柏官方无隶属关系</span></footer>
    </div>`;
  }
  async function action(name) {
    if (pending && name !== 'cancel') return;
    if (name === 'stable' || name === 'prerelease') {
      if (['checking', 'downloading', 'installing'].includes(status?.phase)) return;
      channel = name; status = null; updateMessage = ''; installationConfirmed = false;
      repaint();
      if (native) return action('check');
      return;
    }
    else if (name === 'confirm-install') {
      if (!canInstall()) { updateMessage = '请先保存或关闭当前编辑窗口，等待设置操作完成后再更新。'; repaint(); return; }
      installationConfirmed = true; updateMessage = '确认后将自动退出并重启客户端；配置和已下载皮肤保留。'; repaint(); return;
    }
    else if (name === 'changelog') { if (opened.has(name)) opened.delete(name); else opened.add(name); }
    else if (['check', 'download', 'cancel', 'install'].includes(name)) {
      if (!native) { updateMessage = '请在 Windows 客户端内检查更新；浏览器预览不会下载或替换程序。'; repaint(); return; }
      if (name === 'install' && (!installationConfirmed || !canInstall())) { updateMessage = '请先完成设置操作，再确认安装。'; repaint(); return; }
      if (name === 'install') installationConfirmed = false;
      if (name !== 'cancel') pending = true;
      repaint();
      try {
        const next = await invoke({ check: 'check_updates', download: 'download_update', cancel: 'cancel_update', install: 'install_update' }[name], name === 'check' ? { channel } : undefined);
        if (next) accept(next);
        if (name === 'cancel') updateMessage = '正在取消下载…';
      } catch (error) { updateMessage = `更新未完成：${error}`; }
      finally { if (name !== 'cancel') pending = false; repaint(); }
      return;
    } else return;
    repaint();
  }
  function toggle(event) {
    const id = event.target?.dataset?.aboutDisclosure;
    if (id) { if (event.target.open) opened.add(id); else opened.delete(id); }
  }
  return { render, action, toggle, accept, enter };
}
