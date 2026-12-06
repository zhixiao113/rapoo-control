import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
const errors = [], remoteRequests = [];
await mkdir('artifacts', { recursive: true });
try {
  const page = await browser.newPage({ viewport: { width: 1180, height: 780 }, deviceScaleFactor: 1 });
  page.on('pageerror', error => errors.push(error.message));
  page.on('request', request => { if (!request.url().startsWith('http://127.0.0.1:')) remoteRequests.push(request.url()); });
  await page.goto((process.env.PREVIEW_URL || 'http://127.0.0.1:4186') + '/?view=about');
  await page.getByRole('heading', { name: '关于', exact: true }).waitFor();
  // Match the desktop window layout while keeping all operations in demo mode.
  await page.evaluate(() => document.documentElement.setAttribute('data-native', ''));
  const about = page.getByRole('button', { name: '关于', exact: true });
  assert.equal(await about.getAttribute('aria-current'), 'page');
  const positions = await page.evaluate(() => ({
    about: document.querySelector('.sidebar-about').getBoundingClientRect().bottom,
    battery: document.querySelector('.battery-card').getBoundingClientRect().top,
    horizontalOverflow: document.documentElement.scrollWidth > innerWidth,
  }));
  assert.ok(positions.about <= positions.battery);
  assert.equal(positions.horizontalOverflow, false);
  assert.equal(await page.getByText('鸣谢', { exact: true }).count(), 0);
  await page.screenshot({ path: 'artifacts/about-desktop.png' });
  const firstQuestion = page.locator('[data-about-disclosure="faq-0"]');
  await firstQuestion.locator('summary').click();
  await page.waitForTimeout(50);
  assert.equal(await firstQuestion.getAttribute('open'), null);
  await page.getByRole('button', { name: '预发布', exact: true }).click();
  assert.equal(await page.getByRole('button', { name: '预发布', exact: true }).getAttribute('aria-pressed'), 'true');
  assert.equal(await firstQuestion.getAttribute('open'), null);
  await page.getByRole('button', { name: '检查更新', exact: true }).click();
  await page.getByRole('status').filter({ hasText: '浏览器预览不会下载或替换程序' }).waitFor();
  assert.match(await page.locator('.about-version-pending').textContent(), /尚未检查/);
  await page.getByRole('button', { name: '查看更新日志', exact: true }).click();
  await page.getByRole('heading', { name: '更新日志', exact: true }).waitFor();
  await page.getByRole('button', { name: '查看更新日志', exact: true }).click();
  await page.locator('[data-about-disclosure="faq-0"] summary').click();
  await page.locator('.about-licenses').scrollIntoViewIfNeeded();
  await page.screenshot({ path: 'artifacts/about-details.png' });
  await page.getByRole('button', { name: '软件设置', exact: true }).click();
  await page.getByRole('heading', { name: '软件设置', exact: true }).waitFor();
  await about.click();
  await page.getByRole('heading', { name: '关于', exact: true }).waitFor();
  await page.evaluate(() => document.documentElement.removeAttribute('data-native'));
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: 'artifacts/about-mobile.png', fullPage: true });
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
  assert.deepEqual(errors, []);
  assert.deepEqual(remoteRequests, []);
  await writeFile('artifacts/about-results.json', JSON.stringify({ ok: true, checks: ['navigation above battery', 'FAQ state survives repaint', 'update channels', 'honest preview status', 'changelog toggle', 'return from settings', '390px no overflow', 'no remote requests'], errors }, null, 2));
  console.log('About page interactions and screenshots passed');
} finally { await browser.close(); }
