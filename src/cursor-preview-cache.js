// Keep only local file URLs in memory. Image bytes remain on disk and the
// WebView decodes visible cards through its normal lazy image loading.
export function createCursorPreviewCache({ native, invoke, failed, convert = path => window.__TAURI__.core.convertFileSrc(path) }) {
  const sources = new Map(), pending = new Set(), queued = new Map(), forced = new Set();
  const bundled = new Map(), skipBundled = new Set();
  const displayed = new Set();
  let observer, root = null, running = 0;
  function source(theme) {
    if (!theme) return undefined;
    const thumbnail = bundled.get(theme.id);
    if (thumbnail && !skipBundled.has(theme.id) && thumbnail.preview === theme.preview && thumbnail.release === theme.release) return thumbnail.src;
    return native ? sources.get(theme.id) : theme.preview;
  }
  function update(id, url) {
    displayed.add(id);
    for (const img of root?.querySelectorAll('img[data-skin-preview]') ?? []) {
      if (img.dataset.skinPreview === id) { img.src = url; img.classList.remove('preview-pending'); }
    }
  }
  function pump() {
    while (root && running < 2 && queued.size) {
      const [id, theme] = queued.entries().next().value;
      queued.delete(id); pending.add(id); running++;
      const force = forced.delete(id);
      void Promise.resolve().then(() => invoke('cursor_skin_preview', { id, force })).then(result => {
        if (!result?.path) throw new Error('预览缓存不可用');
        const url = `${convert(result.path)}?v=${encodeURIComponent(result.stamp ?? '')}`;
        sources.set(id, url); update(id, url);
      }).catch(() => { if (root) failed(id); }).finally(() => { pending.delete(id); running--; pump(); });
    }
  }
  function enqueue(theme) {
    if (!theme || sources.has(theme.id) || pending.has(theme.id) || queued.has(theme.id)) return;
    queued.set(theme.id, theme); pump();
  }
  function mount(element, themes) {
    observer?.disconnect(); queued.clear(); root = element;
    const byId = new Map((themes ?? []).map(theme => [theme.id, theme]));
    const images = [...root.querySelectorAll('img[data-skin-preview]')];
    function load(img) {
      const theme = byId.get(img.dataset.skinPreview);
      if (!theme) return;
      const url = source(theme);
      if (url) { update(theme.id,url); return; }
      if (native) enqueue(theme);
    }
    if (typeof IntersectionObserver !== 'undefined') {
      const currentObserver = new IntersectionObserver(entries => {
        if (root !== element || observer !== currentObserver) return;
        for (const entry of entries) {
          const id = entry.target.dataset.skinPreview;
          if (entry.isIntersecting) load(entry.target);
          else queued.delete(id);
        }
      }, { root: root.querySelector('main'), rootMargin: '80px' });
      observer = currentObserver;
      for (const img of images) if (!displayed.has(img.dataset.skinPreview) || !source(byId.get(img.dataset.skinPreview))) observer.observe(img);
    } else { for (const img of images) load(img); }
  }
  function leave() { observer?.disconnect(); observer = null; queued.clear(); root = null; }
  return { source, mount, leave,
    renderSource: theme => displayed.has(theme.id) ? source(theme) : undefined,
    setBundled: manifest => { for (const [id, item] of Object.entries(manifest ?? {})) if (/^\.\/assets\/cursor-previews\/[a-f0-9]{64}\.webp$/.test(item?.src)) bundled.set(id, item); },
    retry: id => { sources.delete(id); displayed.delete(id); skipBundled.add(id); forced.add(id); },
  };
}
