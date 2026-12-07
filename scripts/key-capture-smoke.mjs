import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
const base = process.env.PREVIEW_URL || 'http://127.0.0.1:4196';
await mkdir('artifacts', { recursive: true });
try {
  const page = await browser.newPage({ viewport: { width: 1180, height: 780 } });
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.goto(base);
  await page.locator('button[data-key="6"]').click();
  await page.getByRole('tab', { name: '组合键', exact: true }).click();
  await page.getByRole('button', { name: '自定义按键', exact: true }).click();
  // Dispatch the OS-reserved combination directly in this browser fixture;
  // this checks the editor without sending a secure-attention sequence.
  await page.locator('.capture-key').dispatchEvent('keydown', { key: 'Delete', code: 'Delete', ctrlKey: true, shiftKey: true, altKey: true, metaKey: true });
  assert.equal(await page.locator('.capture-key').textContent(), 'Ctrl + Shift + Alt + Win + Delete');
  await page.getByRole('button', { name: '确定', exact: true }).click();
  await page.reload();
  await page.locator('button[data-key="6"]').click();
  assert.equal(await page.locator('.capture-key').textContent(), 'Ctrl + Shift + Alt + Win + Delete');
  for (const width of [1180, 900, 390]) {
    await page.setViewportSize({ width, height: 844 });
    assert.equal(await page.locator('.capture-key').evaluate(button => button.scrollWidth > button.clientWidth), false);
    assert.equal(await page.locator('#editor').evaluate(dialog => dialog.scrollWidth > dialog.clientWidth), false);
    await page.screenshot({ path: `artifacts/key-shortcut-${width}.png` });
  }
  assert.deepEqual(errors, []);
  console.log('shortcut reload and 1180/900/390px layout passed');
} finally { await browser.close(); }
