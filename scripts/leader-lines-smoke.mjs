import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { BUTTONS } from '../src/store.js';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
await mkdir('artifacts', { recursive: true });
// Physical regions on the supplied image, independent of the layout's anchor list.
const regions = {
  0: [250, 100, 410, 360], 2: [580, 240, 755, 380],
  1: [455, 180, 525, 240], 9: [410, 130, 480, 180], 10: [490, 240, 550, 280],
  4: [590, 390, 655, 475],
  5: [285, 550, 335, 655], 6: [315, 700, 355, 785],
  7: [360, 600, 455, 690], 8: [405, 700, 500, 775],
};
const results = [];
try {
  const page = await browser.newPage();
  await page.goto(process.env.PREVIEW_URL || 'http://127.0.0.1:4173');
  await page.locator('.diagram-mouse').evaluate(img => img.decode());
  const leaderAppearance = await page.locator('.leader-lines polyline').first().evaluate(line => {
    const style = getComputedStyle(line);
    return { stroke: style.stroke, filter: style.filter, width: style.strokeWidth, point: getComputedStyle(document.querySelector('.callout-point')).backgroundColor };
  });
  assert.match(leaderAppearance.stroke, /leader-line-gradient/);
  assert.match(leaderAppearance.filter, /leader-line-glow/);
  assert.equal(leaderAppearance.width, '1.65px');
  assert.equal(leaderAppearance.point, 'rgb(120, 150, 187)');
  async function check() {
    await page.waitForFunction(() => {
      const img = document.querySelector('.diagram-mouse');
      const diagram = document.querySelector('.mouse-diagram');
      const svg = diagram?.querySelector('svg');
      const line = document.querySelector('.leader-lines polyline');
      return img?.complete && line?.getAttribute('points') && Math.abs(svg.viewBox.baseVal.width - diagram.getBoundingClientRect().width) < .1;
    });
    return page.locator('.mouse-diagram').evaluate((diagram, regions) => {
      const img = diagram.querySelector('.diagram-mouse');
      const stage = diagram.getBoundingClientRect(); const box = img.getBoundingClientRect();
      const scale = Math.min(box.width / img.naturalWidth, box.height / img.naturalHeight);
      const originX = box.left - stage.left + (box.width - img.naturalWidth * scale) / 2;
      const originY = box.top - stage.top + (box.height - img.naturalHeight * scale) / 2;
      const buttons = [...diagram.querySelectorAll('.callout')];
      return [...diagram.querySelectorAll('polyline')].map((line, index) => {
        const key = buttons[index].dataset.key; const region = regions[key];
        const points = [...line.points]; const last = points.at(-1); const first = points[0];
        const x = (last.x - originX) / scale; const y = (last.y - originY) / scale;
        const marker = buttons[index].querySelector('.callout-point').getBoundingClientRect();
        return { key, x, y, inRegion: x >= region[0] && x <= region[2] && y >= region[1] && y <= region[3],
          startError: Math.hypot(first.x - (marker.left - stage.left + marker.width / 2), first.y - (marker.top - stage.top + marker.height / 2)) };
      });
    }, regions);
  }
  for (const width of [1440, 1180, 900, 390]) {
    await page.setViewportSize({width, height: 900});
    await page.waitForTimeout(100);
    const lines = await check(); assert.equal(lines.length, 10);
    assert.equal(await page.locator('[data-key="3"]').count(), 0);
    for (const line of lines) { assert.ok(line.inRegion, `${width}px misses physical region: ${JSON.stringify(line)}`); assert.ok(line.startError < 1, `${width}px key ${line.key} misses label marker`); }
    await page.locator('.mouse-diagram').screenshot({path:`artifacts/leader-${width}.png`});
    results.push(`${width}px: all 10 physical endpoints land on their image regions and label markers; no side-wheel press.`);
  }
  await page.setViewportSize({width:1180,height:780});
  await page.locator('.diagram-mouse').evaluate(img => { img.style.width = '32%'; });
  await page.waitForTimeout(100);
  assert.ok((await check()).every(line => line.inRegion && line.startError < 1), 'Image-only resize must update anchors.');
  await page.locator('.diagram-mouse').evaluate(img => img.style.removeProperty('width'));
  await page.locator('#profile-select').selectOption('creative');
  for (const i of [0,1,2,4,5,6,7,8,9,10]) {
    await page.locator(`[data-key="${i}"]`).click();
    assert.equal(await page.locator('#key-form h2').textContent(), `${BUTTONS[i]}设置`);
    await page.getByRole('button',{name:'关闭按键设置',exact:true}).click();
  }
  results.push('Image-only resize updates anchors; every callout still opens its matching editor.');
  await writeFile('artifacts/leader-results.json',JSON.stringify({passed:results},null,2));
  console.log(results.join('\n'));
} finally { await browser.close(); }
