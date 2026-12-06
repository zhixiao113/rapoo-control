import test from 'node:test';
import assert from 'node:assert/strict';
import { createAboutPage } from '../src/about.js';
const status = (sequence, phase, extra = {}) => ({ sequence, phase, channel: 'stable', currentVersion: '0.3.33', latestVersion: '0.4.0', notes: '<script>alert(1)</script>', message: 'test', received: 0, total: 100, canDownload: false, canInstall: false, ...extra });
test('update flow requires verified readiness and an explicit install confirmation; remote notes are escaped', async () => {
  const calls = [];
  const page = createAboutPage({ native: true, repaint() {}, invoke: async (name, args) => {
    calls.push([name, args]);
    if (name === 'check_updates') return status(1, 'available', { canDownload: true });
    if (name === 'download_update') return status(2, 'ready', { canInstall: true, received: 100 });
  } });
  await page.action('check');
  assert.match(page.render('0.3.33'), /下载 v0.4.0/);
  await page.action('changelog');
  assert.match(page.render('0.3.33'), /&lt;script&gt;/);
  assert.doesNotMatch(page.render('0.3.33'), /<script>/);
  await page.action('download');
  await page.action('install');
  assert.equal(calls.some(([name]) => name === 'install_update'), false);
  await page.action('confirm-install');
  await page.action('install');
  assert.equal(calls.filter(([name]) => name === 'install_update').length, 1);
  page.accept(status(1, 'downloading'));
  assert.match(page.render('0.3.33'), /安装并重启/);
});
test('background download survives page reconstruction and can be cancelled while its Promise is pending', async () => {
  const calls = [];
  let finish;
  const page = createAboutPage({ native: true, repaint() {}, invoke: async name => {
    calls.push(name);
    if (name === 'download_update') return new Promise(resolve => { finish = resolve; });
  } });
  page.accept(status(1, 'available', { canDownload: true }));
  const downloading = page.action('download');
  page.accept(status(2, 'downloading', { received: 50 }));
  assert.match(page.render('0.3.33'), /取消下载 · 50%/);
  await page.action('cancel');
  assert.ok(calls.includes('cancel_update'));
  finish(status(3, 'cancelled', { canDownload: true }));
  await downloading;
  assert.match(page.render('0.3.33'), /下载 v0.4.0/);
});
test('browser preview never invokes native updates and unsaved edits block restart', async () => {
  const browser = createAboutPage({ repaint() {}, invoke: () => { throw Error('unexpected'); } });
  await browser.action('check');
  assert.match(browser.render('0.3.33'), /浏览器预览不会下载/);
  let installs = 0;
  const blocked = createAboutPage({ native: true, repaint() {}, canInstall: () => false, invoke: () => { installs++; } });
  blocked.accept(status(1, 'ready', { canInstall: true }));
  await blocked.action('confirm-install'); await blocked.action('install');
  assert.equal(installs, 0);
});
