import { MODIFIER_KEYS, SINGLE_KEYS } from './store.js';

// Use physical key codes so IME layout/case does not change the stored key.
// Modifier-only actions remain available through the separate radio choices.
export function capturedShortcut(event) {
  if (event.isComposing || event.keyCode === 229 || event.repeat || event.getModifierState?.('AltGraph')) return null;
  const singleKey = (event.code || '').replace(/^Key/, '').replace(/^Digit/, '');
  if (!SINGLE_KEYS.includes(singleKey)) return null;
  const flags = [event.ctrlKey, event.shiftKey, event.altKey, event.metaKey];
  return { singleKey, modifiers: MODIFIER_KEYS.filter((_, index) => flags[index]) };
}

export function shortcutAction(modifiers, singleKey) {
  if (!SINGLE_KEYS.includes(singleKey) || modifiers.some(modifier => !MODIFIER_KEYS.includes(modifier)) || new Set(modifiers).size !== modifiers.length) return null;
  const ordered = MODIFIER_KEYS.filter(modifier => modifiers.includes(modifier));
  return ordered.length ? `combo:${[...ordered, singleKey].join('+')}` : singleKey;
}
