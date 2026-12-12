import { createCursorPreviewCache } from './cursor-preview-cache.js';
const escape = value => String(value).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const size = bytes => `${(bytes / 1048576).toFixed(1)} MB`;
export const SKIN_STYLES = ['全部', '极简', '拟物', '磨砂', '霓虹', '像素风', '二次元', '动态'];
export const CURSOR_COLLECTIONS = [
  { id: 'personal', name: 'Windows 指针收集库', url: 'https://github.com/marcelofrau/personal-cursor-set', description: '多来源主题索引，授权因主题而异，按原项目核对。' },
  { id: 'anime', name: '二次元指针收集', url: 'https://github.com/SamToki/Sam-Toki-Mouse-Cursors', description: '包含已按 CC BY-NC-SA 3.0 收录的主题；角色素材另受原权利人版权约束。' },
];
export function createCursorSkins({ native, invoke, notify, repaint }) {
  let themes = null, loading = false, error = '', query = '', active = false, observed = false, managing = false;
  const downloads = new Map(), attempts = new Map(), brokenPreviews = new Set();
  const previews = createCursorPreviewCache({ native, invoke, failed: id => { brokenPreviews.add(id); refresh(); } });
  let style = '全部', library = false;
  function refresh() { if (active) repaint(); }
  const localTheme = d => ({ id: d.id, name: d.name || '本地皮肤', author: '本地导入', description: '导入自本地 ZIP 压缩包或文件夹', bytes: d.received || 0, tags: [], release: '本地导入', license: '本地文件', licenseUrl: '', repository: '', tone: 'local', imported: true });
  const importedThemes = () => library ? [...downloads.values()].filter(d => d.imported && d.status === 'downloaded').map(localTheme) : [];
  async function syncStatus() {
    if (!native) return;
    const before = new Map(downloads);
    try {
      const current = await invoke('cursor_skin_status');
      for (const [id, item] of before) {
        if (item.status === 'downloaded' && downloads.get(id) === item && !current.some(record => record.id === id)) downloads.delete(id);
      }
      for (const item of current) { if (downloads.get(item.id) === before.get(item.id)) downloads.set(item.id, item); }
      refresh();
    }
    catch (failure) { notify(`读取下载记录失败：${failure}`); }
  }
  async function enter(options = {}) {
    const nextLibrary = Boolean(options.library);
    if (library !== nextLibrary) { query = ''; style = '全部'; }
    library = nextLibrary;
    active = true;
    if (loading) return;
    if (themes) { refresh(); await syncStatus(); return; }
    loading = true; error = ''; refresh();
    try {
      const [response, thumbnails] = await Promise.all([
        fetch(new URL('./cursor-themes.json', import.meta.url)),
        fetch(new URL('./cursor-preview-thumbnails.json', import.meta.url)).then(async response => response.ok ? response.json() : {}).catch(() => ({})),
      ]);
      if (!response.ok) throw new Error('无法读取皮肤目录');
      themes = await response.json();
      previews.setBundled(thumbnails);
    } catch (failure) { error = failure.message; }
    finally { loading = false; refresh(); }
    if (themes) await syncStatus();
  }
  function render() {
    const matches = theme => (style === '全部' || theme.tags?.includes(style)) && `${theme.name} ${theme.author} ${theme.description}`.toLowerCase().includes(query.toLowerCase());
    const filtered = [...(themes ?? []).filter(theme => (!library || downloads.get(theme.id)?.status === 'downloaded') && matches(theme)), ...importedThemes().filter(matches)];
    const busy = managing || [...downloads.values()].some(d => d.status === 'downloading');
    return `<section class="cursor-skins"><div class="page-header"><div class="skins-tabs" role="tablist" aria-label="指针皮肤"><button role="tab" id="skin-market-tab" aria-controls="skin-panel" aria-selected="${!library}" tabindex="${library ? -1 : 0}" class="${!library ? 'active' : ''}" data-skin-action="market">市场</button><button role="tab" id="skin-library-tab" aria-controls="skin-panel" aria-selected="${library}" tabindex="${library ? 0 : -1}" class="${library ? 'active' : ''}" data-skin-action="library">仓库</button></div><span class="skins-count">${library ? [...downloads.values()].filter(d => d.status === 'downloaded').length : themes?.length ?? '—'} 款${library ? '已下载' : '精选'} · Windows</span></div><div id="skin-panel" role="tabpanel" aria-labelledby="${library ? 'skin-library-tab' : 'skin-market-tab'}"><div class="skins-toolbar"><label class="skins-search"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" aria-hidden="true"><circle cx="10" cy="10" r="6"/><path d="m15 15 6 6"/></svg><input id="skin-search" type="search" placeholder="搜索皮肤名称或作者" aria-label="搜索指针皮肤" value="${escape(query)}"></label><div class="skins-toolbar-side"><label class="skin-style-filter">风格<select id="skin-style" aria-label="筛选指针风格">${SKIN_STYLES.map(item => `<option value="${item}" ${item === style ? 'selected' : ''}>${item}</option>`).join('')}</select></label>${library && native ? '<button class="button secondary skin-import" data-skin-action="import">导入压缩包</button><button class="button secondary skin-import" data-skin-action="import-folder">导入文件夹</button>' : ''}</div></div><p class="skins-notice">${native ? '点击下载后保存到本地；启用后切换 Windows 指针，可随时取消启用恢复原方案。仓库支持导入本地指针皮肤。' : '浏览器预览模式：下载会交给浏览器，原生客户端提供本地下载进度与文件管理。'}</p>${error ? `<div class="skins-empty" role="alert">${escape(error)}<button class="button secondary" data-skin-action="reload">重新加载</button></div>` : loading || !themes ? '<div class="skins-empty" role="status">正在加载皮肤目录…</div>' : `<div class="skins-grid">${filtered.map(theme => {
      const download = downloads.get(theme.id), status = download?.status;
      const percent = Math.min(100, Math.floor((download?.received ?? 0) / theme.bytes * 100));
      const label = status === 'downloading' ? `下载中 ${percent}%` : status === 'error' || status === 'cancelled' ? '重新下载' : '下载皮肤';
      const previewSource = previews.renderSource(theme);
      return `<article class="skin-card" data-skin-id="${theme.id}"><div class="skin-preview ${theme.tone}">${theme.imported ? '<span class="skin-preview-local">本地导入 · 无预览</span>' : brokenPreviews.has(theme.id) ? `<button class="skin-preview-fallback" data-skin-action="preview-retry" data-skin="${theme.id}">预览暂不可用 · 点击重试</button>` : `<img width="640" height="400" loading="lazy" decoding="async" fetchpriority="low" referrerpolicy="no-referrer" ${previewSource ? `src="${escape(previewSource)}"` : 'class="preview-pending"'} alt="${escape(theme.name)} 指针样式预览" data-skin-preview="${theme.id}">`}<span class="skin-platform">Windows</span></div><div class="skin-content"><h2 title="${escape(theme.name)}">${escape(theme.name)}</h2><p class="skin-description" title="${escape(theme.description)}">${escape(theme.description)}</p><div class="skin-meta"><span>${escape(theme.author)}</span><span>${size(theme.bytes)}</span></div>${theme.imported ? '' : `<div class="skin-links"><button data-skin-action="source" data-skin="${theme.id}" aria-label="查看 ${escape(theme.name)} 项目来源">项目来源 ↗</button><button data-skin-action="license" data-skin="${theme.id}" aria-label="查看 ${escape(theme.name)} 许可证">${theme.license} ↗</button></div>`}<div class="skin-download-status" aria-live="polite">${status === 'downloading' ? `<progress max="100" value="${percent}" aria-label="${escape(theme.name)} 下载进度"></progress>` : `<span class="${status === 'error' ? 'skin-error' : ''}" title="${escape(download?.message ?? '')}">${escape(theme.imported ? '已导入 · 本地文件' : status === 'downloaded' ? '已下载 · ZIP 压缩包' : status === 'cancelled' ? '下载已取消' : status === 'error' ? download.message : `${theme.release} · 原作者发布`)}</span>`}</div><div class="skin-actions">${status === 'downloaded' ? `<button class="button secondary skin-delete" data-skin-action="delete" data-skin="${theme.id}" ${busy ? 'disabled' : ''}>删除</button><button class="button primary" data-skin-action="${download.enabled ? 'disable' : 'enable'}" data-skin="${theme.id}" ${busy ? 'disabled' : ''}>${download.enabled ? '取消启用' : '启用'}</button>` : `<button class="button primary" data-skin-action="download" data-skin="${theme.id}" ${busy ? 'disabled' : ''}>${label}</button>` }${status === 'error' ? `<button class="skin-cancel" data-skin-action="folder" data-skin="${theme.id}">下载目录</button>` : ''}${status === 'downloading' ? `<button class="skin-cancel" data-skin-action="cancel" data-skin="${theme.id}">取消</button>` : ''}</div></div></article>`;
    }).join('')}</div>${filtered.length ? '' : `<div class="skins-empty">${library ? '暂无匹配的已下载皮肤，先到市场下载，或点击「导入」添加本地指针皮肤。' : '该风格暂无已核验主题，可更换筛选或查看下方收集库。'}</div>`}`}${library ? '' : `<section class="skin-collections"><h2>发现更多 · GitHub 收集库</h2><div>${CURSOR_COLLECTIONS.map(item => `<button data-skin-action="collection" data-skin="${item.id}"><strong>${item.name} ↗</strong><span>${item.description}</span></button>`).join('')}</div></section>`}<p class="skins-attribution">预览与指针作品归原作者所有，许可证及使用说明以项目来源为准。</p></div></section>`;
  }
  async function action(type, id) {
    if (type === 'market' || type === 'library') { await enter({ library: type === 'library' }); return; }
    if (type === 'collection') { const collection = CURSOR_COLLECTIONS.find(item => item.id === id); if (!collection) return; try { if (native) await invoke('open_cursor_collection', { id }); else window.open(collection.url, '_blank', 'noopener,noreferrer'); } catch (failure) { notify(String(failure)); } return; }
    const theme = themes?.find(item => item.id === id) ?? (downloads.get(id)?.imported ? localTheme(downloads.get(id)) : undefined);
    if (type === 'reload') { if (!loading) { themes = null; await enter({ library }); } return; }
    if (type === 'import' || type === 'import-folder') {
      if (!native) { notify('请在 Windows 客户端中导入皮肤。'); return; }
      if (managing || [...downloads.values()].some(d => d.status === 'downloading')) return;
      managing = true; refresh();
      try {
        const result = await invoke('import_cursor_skin', { mode: type === 'import' ? 'file' : 'folder' });
        if (result?.cancelled) notify('已取消导入。');
        else if (result?.records) { downloads.clear(); for (const item of result.records) downloads.set(item.id, item); notify('皮肤已导入，可在仓库中启用。'); }
      } catch (failure) { notify(`导入未完成：${failure}`); await syncStatus(); }
      finally { managing = false; refresh(); }
      return;
    }
    if (!theme) return;
    if (type === 'preview-retry') { brokenPreviews.delete(id); previews.retry(id); refresh(); return; }
    try {
      if (['source', 'license'].includes(type)) {
        if (native) await invoke('open_cursor_skin_link', { id, license: type === 'license' });
        else window.open(type === 'license' ? theme.licenseUrl : theme.repository, '_blank', 'noopener,noreferrer');
      } else if (type === 'folder') await invoke('open_cursor_skin_folder', { id });
      else if (type === 'cancel') await invoke('cancel_cursor_skin', { id });
      else if (type === 'enable' || type === 'disable' || type === 'delete') {
        if (!native) { notify('请在 Windows 客户端中启用、取消启用或删除皮肤。'); return; }
        if (managing || [...downloads.values()].some(d => d.status === 'downloading')) return;
        attempts.set(id, (attempts.get(id) ?? 0) + 1);
        managing = true; refresh();
        try {
          const current = await invoke(type === 'enable' ? 'enable_cursor_skin' : type === 'disable' ? 'disable_cursor_skin' : 'delete_cursor_skin', { id });
          downloads.clear(); for (const item of current) downloads.set(item.id, item);
          notify(type === 'enable' ? '指针皮肤已启用。' : type === 'disable' ? '已取消启用，恢复原指针方案。' : '皮肤已删除。');
        } catch (failure) { notify(`操作未完成：${failure}`); await syncStatus(); }
        finally { managing = false; refresh(); }
      }
      else if (type === 'download') {
        if (!native) { window.open(theme.url, '_blank', 'noopener,noreferrer'); notify('已交给浏览器下载，请查看浏览器下载列表。'); return; }
        if (managing || [...downloads.values()].some(d => d.status === 'downloading')) return;
        const attempt = (attempts.get(id) ?? 0) + 1;
        attempts.set(id, attempt);
        downloads.set(id, { id, status: 'downloading', received: 0 }); refresh();
        try { const result = await invoke('download_cursor_skin', { id }); if (attempts.get(id) === attempt) downloads.set(id, result); }
        catch (failure) { if (attempts.get(id) === attempt) downloads.set(id, { id, status: 'error', received: 0, message: String(failure) }); }
        if (attempts.get(id) === attempt) refresh();
      }
    } catch (failure) { notify(`操作未完成：${failure}`); }
  }
  function observe() {
    if (observed || !native) return;
    observed = true;
    void window.__TAURI__.event.listen('cursor-skin-progress', event => {
      downloads.set(event.payload.id, event.payload);
      if (event.payload.status === 'downloading' && active) {
        const card = document.querySelector(`[data-skin-id="${CSS.escape(event.payload.id)}"]`);
        const progress = card?.querySelector('progress');
        if (progress) {
          const theme = themes?.find(t => t.id === event.payload.id);
          const percent = theme ? Math.min(100, Math.floor(event.payload.received / theme.bytes * 100)) : 0;
          progress.value = percent;
          const button = card.querySelector('[data-skin-action="download"]');
          if (button) button.textContent = `下载中 ${percent}%`;
          return;
        }
      }
      refresh();
    }).catch(failure => { observed = false; notify(`下载进度不可用：${failure}`); });
  }
  return { render, enter, leave: () => { active = false; previews.leave(); }, action, observe,
    mountPreviews: element => { if (active) previews.mount(element, themes); },
    search: value => { query = value; refresh(); },
    filter: value => { if (SKIN_STYLES.includes(value)) { style = value; refresh(); } },
    previewFailed: id => { brokenPreviews.add(id); refresh(); },
  };
}
