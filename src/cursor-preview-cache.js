// Keep only local file URLs in memory. Image bytes remain on disk and the
// WebView decodes visible cards through its normal lazy image loading.
export function createCursorPreviewCache({ native, invoke, failed, convert = path => window.__TAURI__.core.convertFileSrc(path) }) {
  const sources = new Map(), pending = new Set(), queued = new Map(), forced = new Set();
  let observer, root = null, running = 0;
  const source = theme => native ? sources.get(theme.id) : theme.preview;
  function update(id, url) {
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
    if (!native) return;
    const byId = new Map((themes ?? []).map(theme => [theme.id, theme]));
    const images = [...root.querySelectorAll('img[data-skin-preview]')];
    if (typeof IntersectionObserver !== 'undefined') {
      const currentObserver = new IntersectionObserver(entries => {
        if (root !== element || observer !== currentObserver) return;
        for (const entry of entries) if (entry.isIntersecting) { currentObserver.unobserve(entry.target); enqueue(byId.get(entry.target.dataset.skinPreview)); }
      }, { root: root.querySelector('main'), rootMargin: '180px' });
      observer = currentObserver;
      for (const img of images) if (!sources.has(img.dataset.skinPreview)) observer.observe(img);
    } else { for (const img of images) enqueue(byId.get(img.dataset.skinPreview)); }
  }
  function leave() { observer?.disconnect(); observer = null; queued.clear(); root = null; }
  return { source, mount, leave,
    retry: id => { sources.delete(id); forced.add(id); },
  };
}
