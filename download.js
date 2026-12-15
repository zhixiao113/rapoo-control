(() => {
  const repository = 'https://github.com/zhixiao113/rapoo-control';
  const endpoint = 'https://api.github.com/repos/zhixiao113/rapoo-control/releases/latest';
  const ASSET_NAME = 'RapooControl-Setup.exe';
  const CACHE_KEY = 'rapoo-release-cache-v1';
  const CACHE_TTL = 10 * 60 * 1000;

  const buttons = [...document.querySelectorAll('[data-release-download]')];
  const status = document.querySelector('[data-download-status]');
  const versionNodes = [...document.querySelectorAll('[data-release-version]')];
  const dateNodes = [...document.querySelectorAll('[data-release-date]')];
  const sizeNodes = [...document.querySelectorAll('[data-release-size]')];
  let pending = false;

  const toMiB = bytes => `${(bytes / 1048576).toFixed(1)} MiB`;

  function readCache() {
    try {
      const raw = sessionStorage.getItem(CACHE_KEY);
      if (!raw) return null;
      const cached = JSON.parse(raw);
      if (!cached || typeof cached.at !== 'number') return null;
      if (Date.now() - cached.at > CACHE_TTL) return null;
      return cached.release;
    } catch {
      return null;
    }
  }

  function writeCache(release) {
    try {
      sessionStorage.setItem(CACHE_KEY, JSON.stringify({ at: Date.now(), release }));
    } catch {
      /* 隐私模式或配额满时忽略，不影响页面 */
    }
  }

  function validate(release) {
    if (!release || release.draft !== false || release.prerelease !== false) return false;
    if (typeof release.tag_name !== 'string' || !release.tag_name) return false;
    return Array.isArray(release.assets);
  }

  function findAsset(release) {
    const asset = release.assets.find(item => item && item.name === ASSET_NAME && item.state === 'uploaded');
    if (!asset) return null;
    const expected = `${repository}/releases/download/${encodeURIComponent(release.tag_name)}/${ASSET_NAME}`;
    if (asset.browser_download_url !== expected) return null;
    if (!Number.isSafeInteger(asset.size) || asset.size <= 0) return null;
    return asset;
  }

  /* 把版本号、日期、体积填进页面上所有带 data-release-* 的位置 */
  function fillRelease(release, asset) {
    for (const node of versionNodes) node.textContent = release.tag_name;

    const date = new Date(release.published_at);
    if (!Number.isNaN(date.getTime())) {
      /* 与页面上更新日志的日期格式保持一致：2026-12-08 */
      const text = [
        date.getUTCFullYear(),
        String(date.getUTCMonth() + 1).padStart(2, '0'),
        String(date.getUTCDate()).padStart(2, '0'),
      ].join('-');
      for (const node of dateNodes) node.textContent = text;
    }

    if (asset) {
      const text = toMiB(asset.size);
      for (const node of sizeNodes) {
        node.textContent = text;
        const row = node.closest('[data-release-size-row]');
        if (row) row.hidden = false;
        node.hidden = false;
      }
    } else {
      /* 没有安装包就不显示体积，避免出现「以正式版为准 安装包」这种半截话 */
      for (const node of sizeNodes) {
        const row = node.closest('[data-release-size-row]');
        if (row) row.hidden = true;
        else node.hidden = true;
      }
    }
  }

  async function fetchLatest(force) {
    if (!force) {
      const cached = readCache();
      if (cached) return cached;
    }

    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 15000);
    try {
      const response = await fetch(endpoint, {
        cache: 'no-store',
        credentials: 'omit',
        headers: { Accept: 'application/vnd.github+json' },
        signal: controller.signal,
      });
      if (!response.ok) {
        throw new Error(response.status === 403 || response.status === 429
          ? 'GitHub 查询暂时受限，请稍后重试。'
          : response.status === 404 ? '暂未发布正式版本。' : '查询正式版失败，请稍后重试。');
      }
      const release = await response.json();
      if (!validate(release)) throw new Error('未获取到有效的正式版信息，请稍后重试。');
      writeCache(release);
      return release;
    } catch (error) {
      if (controller.signal.aborted) throw new Error('查询超时，请检查网络后重试。');
      if (error instanceof TypeError) throw new Error('无法连接 GitHub，请检查网络后重试。');
      throw error;
    } finally {
      clearTimeout(timeout);
    }
  }

  /* 首屏静默填充：失败就保留页面上的静态兜底文案，不打扰访客 */
  async function hydrate() {
    if (!versionNodes.length && !dateNodes.length && !sizeNodes.length) return;
    try {
      const release = await fetchLatest(false);
      fillRelease(release, findAsset(release));
    } catch {
      /* 保持兜底文案 */
    }
  }

  for (const button of buttons) {
    button.addEventListener('click', async event => {
      event.preventDefault();
      if (pending) return;
      const name = button.dataset.releaseDownload;
      if (name !== ASSET_NAME) return;
      pending = true;
      for (const item of buttons) {
        item.setAttribute('aria-disabled', 'true');
        item.setAttribute('aria-busy', 'true');
      }
      if (status) status.textContent = '正在查询最新正式版…';
      try {
        const release = await fetchLatest(true);
        const asset = findAsset(release);
        fillRelease(release, asset);
        if (!asset) {
          throw new Error(`最新正式版 ${release.tag_name} 暂未提供安装包，请稍后重试。`);
        }
        if (status) status.textContent = `正在下载正式版 ${release.tag_name}…`;
        window.location.assign(asset.browser_download_url);
      } catch (error) {
        if (status) status.textContent = error.message || '查询失败，请稍后重试。';
      } finally {
        pending = false;
        for (const item of buttons) {
          item.removeAttribute('aria-disabled');
          item.removeAttribute('aria-busy');
        }
      }
    });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', hydrate, { once: true });
  } else {
    hydrate();
  }
})();
