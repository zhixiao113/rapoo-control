import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createAboutPage, projectWebsite } from '../src/about.js';

test('About advertises and links to the public project website for both modes', () => {
  assert.equal(projectWebsite, 'https://zhixiao113.github.io/rapoo-control/');
  for (const native of [true, false]) {
    const html = createAboutPage({ native, repaint() {} }).render('0.3.56');
    assert.match(html, /href="https:\/\/zhixiao113\.github\.io\/rapoo-control\/" target="_blank" rel="noopener noreferrer"[^>]*>.*?<strong>官网<\/strong><small>下载与更新<\/small>/s);
    assert.doesNotMatch(html, /data-about-noop|暂定/);
  }
});
