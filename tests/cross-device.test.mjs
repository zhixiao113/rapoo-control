import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createCrossDevices } from '../src/cross-device.js';

function fixture(native = true) {
  const state = { snapshot: { connected: true, connection:'radio' }, calls:[], error:null, pending:false, local:true };
  const page = createCrossDevices({ native, snapshot: () => state.snapshot, icon: () => '', repaint() {},
    notify: message => { state.error = message; },
    sendOther: async () => { state.calls.push('switch'); },
    checkLocal: async () => { state.calls.push('local'); return state.local; },
    legacyApi: {
      pending: async () => state.pending,
      restore: async () => { state.calls.push('restore'); state.pending=false; },
    },
  });
  return { page, state };
}

test('shows two clickable cards without channel controls, trial outcomes or bottom key options', () => {
  const {page} = fixture();
  const html = page.render();
  assert.match(html, /<button[^>]*data-cross-action="local"/);
  assert.match(html, /<button[^>]*data-cross-action="other"/);
  assert.match(html, /另一台电脑/);
  assert.match(html, /本机接收器为 A，第二只接收器为 B/);
  assert.doesNotMatch(html, /信道|试切未完成|<select|启用底键|检测按键/);
});

test('click on the other computer sends once without prompting or inventing target confirmation', async () => {
  let complete;
  const sent = [];
  const page = createCrossDevices({
    native:true, snapshot: () => ({connected:true, connection:'radio'}), icon:() => '', repaint() {},
    sendOther: () => {sent.push('sent'); return new Promise(r=>{complete=r;});},
    notify() {},
  });
  const sending = page.action('other');
  await page.action('other');
  assert.deepEqual(sent,['sent']);
  assert.match(page.render(), /正在向另一台设备发送/);
  complete();
  await sending;
  assert.match(page.render(), /请移动鼠标，确认另一台设备/);
  assert.doesNotMatch(page.render(), /另一台电脑已连接/);
});

test('local card checks link without transmitting; while away return is honest and blocked from sending', async () => {
  const {page,state} = fixture();
  await page.enter();
  await page.action('local');
  assert.match(page.render(), /已经在本机/);
  state.snapshot = {connected:false, connection:'radio'};
  state.local = false;
  await page.action('other');
  await page.action('local');
  assert.deepEqual(state.calls,['local','local']);
  assert.match(page.render(), /拔掉手机的接收器/);
});

test('browser switches both cards as a demonstration without any native calls', async () => {
  const {page,state} = fixture(false);
  await page.enter();
  await page.action('other');
  assert.match(page.render(), /cross-line-B/);
  await page.action('local');
  assert.match(page.render(), /cross-line-A/);
  assert.deepEqual(state.calls,[]);
});

test('restoration appears only if an old binding exists and disappears after verified restore', async () => {
  const {page,state} = fixture();
  await page.enter();
  assert.doesNotMatch(page.render(), /恢复原设置/);
  state.pending = true;
  await page.enter();
  assert.match(page.render(), /恢复原设置/);
  state.snapshot = {connected:false};
  await page.action('restore');
  assert.deepEqual(state.calls,[]);
  state.snapshot = {connected:true,connection:'radio'};
  await page.action('restore');
  assert.deepEqual(state.calls,['restore']);
  assert.doesNotMatch(page.render(), /恢复原设置/);
});
