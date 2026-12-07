import test from 'node:test';
import assert from 'node:assert/strict';
import { capturedShortcut, shortcutAction } from '../src/key-capture.js';
import { createState, validateState } from '../src/store.js';

test('physical single keys and combinations capture modifiers together and survive profile storage', () => {
  for (const [event, expected] of [
    [{ code: 'KeyC', ctrlKey: true }, 'combo:Ctrl+C'],
    [{ code: 'KeyA', altKey: true }, 'combo:Alt+A'],
    [{ code: 'KeyS', ctrlKey: true, shiftKey: true }, 'combo:Ctrl+Shift+S'],
    [{ code: 'F8', ctrlKey: true, altKey: true }, 'combo:Ctrl+Alt+F8'],
    [{ code: 'KeyR', metaKey: true }, 'combo:Win+R'],
    [{ code: 'Tab', shiftKey: true }, 'combo:Shift+Tab'],
    [{ code: 'Digit1', ctrlKey: true }, 'combo:Ctrl+1'],
    [{ code: 'Escape', altKey: true }, 'combo:Alt+Escape'],
    [{ code: 'F8' }, 'F8'],
  ]) {
    const captured = capturedShortcut(event);
    const action = shortcutAction(captured.modifiers, captured.singleKey);
    assert.equal(action, expected);
    const ui = createState(); ui.profiles[0].keys[6] = action;
    assert.equal(validateState(JSON.parse(JSON.stringify(ui))).profiles[0].keys[6], expected);
  }
});

test('modifier-only, unsupported, repeated, IME and AltGraph events never complete a recording', () => {
  for (const event of [
    { code: 'ControlLeft', ctrlKey: true }, { code: 'AltRight', altKey: true },
    { code: 'KeyC', ctrlKey: true, repeat: true }, { code: 'KeyC', isComposing: true },
    { code: 'KeyC', keyCode: 229 }, { code: 'KeyQ', getModifierState: () => true },
    { code: 'Numpad1' }, { code: 'Semicolon' }, {},
  ]) assert.equal(capturedShortcut(event), null);
  assert.equal(shortcutAction(['Ctrl', 'Ctrl'], 'C'), null);
  assert.equal(shortcutAction(['Meta'], 'C'), null);
  assert.equal(shortcutAction(['Ctrl'], ''), null);
});
