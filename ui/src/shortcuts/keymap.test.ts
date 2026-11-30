import { describe, expect, it } from 'vitest';

import { actionOf, isShortcutOf, KEYMAP, matches } from './keymap';

function press(key: string, init: KeyboardEventInit = {}): KeyboardEvent {
  return new KeyboardEvent('keydown', { key, ...init });
}

describe('KEYMAP', () => {
  it('gives no shortcut to two actions', () => {
    const combos = Object.values(KEYMAP).flatMap((shortcuts) =>
      shortcuts.map((s) => `${s.modifier}+${s.key.toLowerCase()}`),
    );
    expect(new Set(combos).size).toBe(combos.length);
  });

  it('rejects with Delete, ⌫ and ⌘⌫ (Ctrl+⌫)', () => {
    expect(isShortcutOf(press('Delete'), 'reject')).toBe(true);
    expect(isShortcutOf(press('Backspace'), 'reject')).toBe(true);
    expect(isShortcutOf(press('Backspace', { metaKey: true }), 'reject')).toBe(true);
    expect(isShortcutOf(press('Backspace', { ctrlKey: true }), 'reject')).toBe(true);
    expect(isShortcutOf(press('Backspace', { shiftKey: true }), 'reject')).toBe(false);
  });
});

describe('matches', () => {
  it('needs the primary modifier exactly when the shortcut has it', () => {
    expect(matches(press('z', { ctrlKey: true }), KEYMAP.undo[0])).toBe(true);
    expect(matches(press('z', { metaKey: true }), KEYMAP.undo[0])).toBe(true);
    expect(matches(press('z'), KEYMAP.undo[0])).toBe(false);
    expect(matches(press('Delete', { ctrlKey: true }), KEYMAP.reject[0])).toBe(false);
  });

  it('needs Shift exactly when the shortcut has it, for named keys', () => {
    expect(matches(press('ArrowLeft', { shiftKey: true }), KEYMAP.panLeft[0])).toBe(true);
    expect(matches(press('ArrowLeft'), KEYMAP.panLeft[0])).toBe(false);
    expect(matches(press('ArrowLeft', { shiftKey: true }), KEYMAP.previous[0])).toBe(false);
    expect(actionOf(press('ArrowLeft', { shiftKey: true }), ['previous', 'panLeft'])).toBe(
      'panLeft',
    );
  });

  it('ignores Shift for printable characters, which may need it', () => {
    expect(matches(press('+', { shiftKey: true }), KEYMAP.zoomIn[0])).toBe(true);
    expect(matches(press('+'), KEYMAP.zoomIn[0])).toBe(true);
    expect(matches(press('+', { ctrlKey: true }), KEYMAP.zoomIn[0])).toBe(false);
  });

  it('ignores the case of letters, e.g. with Caps Lock', () => {
    expect(matches(press('Z', { ctrlKey: true }), KEYMAP.undo[0])).toBe(true);
  });
});

describe('actionOf', () => {
  it('finds only among the given actions', () => {
    expect(actionOf(press('Delete'), ['reject', 'close'])).toBe('reject');
    expect(actionOf(press('Delete'), ['close'])).toBeUndefined();
    expect(actionOf(press('Backspace'), ['close', 'reject'])).toBe('reject');
  });
});
