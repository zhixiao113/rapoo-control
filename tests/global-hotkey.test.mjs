import test from 'node:test';
import assert from 'node:assert/strict';
import { lockShortcut } from '../src/global-hotkey.js';
test('global lock shortcut accepts modified keys without changing mouse key action capture', () => {
  assert.deepEqual(lockShortcut({ code: 'F8', ctrlKey: true, altKey: true }), { value: 'Ctrl+Alt+F8', error: '' });
  assert.equal(lockShortcut({ code: 'KeyS', ctrlKey: true, shiftKey: true }).value, 'Ctrl+Shift+S');
  assert.equal(lockShortcut({ code: 'Space', metaKey: true, ctrlKey: true }).value, 'Ctrl+Win+Space');
});
test('global lock capture rejects unmodified, system-reserved, repeated and IME keys', () => {
  for (const event of [{ code: 'KeyA' }, { code: 'KeyA', shiftKey: true }, { code: 'F12', ctrlKey: true }, { code: 'KeyL', metaKey: true }, { code: 'Delete', ctrlKey: true, altKey: true }]) {
    const result = lockShortcut(event); assert.equal(result.value, null); assert.ok(result.error);
  }
  for (const event of [{ code: 'KeyA', ctrlKey: true, repeat: true }, { code: 'KeyA', ctrlKey: true, isComposing: true }, { code: 'ControlLeft', ctrlKey: true }]) assert.deepEqual(lockShortcut(event), { value: null, error: '' });
});
