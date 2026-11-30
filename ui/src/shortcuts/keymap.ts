/** Every keyboard action of the app. */
export type ShortcutAction =
  | 'previous'
  | 'next'
  | 'close'
  | 'reject'
  | 'accept'
  | 'undo'
  | 'zoomIn'
  | 'zoomOut'
  | 'zoomFit'
  | 'zoomActual'
  | 'panLeft'
  | 'panRight'
  | 'panUp'
  | 'panDown'
  | 'refresh'
  | 'menu'
  | 'menuUp'
  | 'menuDown'
  | 'cutSeries'
  | 'removeFromSeries';

/**
 * A key combination: `key` as in `KeyboardEvent.key` (letters lower case),
 * pressed alone, with Shift, or with the platform's primary modifier (Ctrl,
 * Cmd on macOS).
 */
export interface Shortcut {
  key: string;
  modifier: 'none' | 'shift' | 'primary';
}

/** The shortcuts of an action; the first one is the one shown in labels. */
export type Shortcuts = readonly [Shortcut, ...Shortcut[]];

/**
 * The shortcuts of every action. No shortcut belongs to two actions; a unit
 * test checks it.
 */
export const KEYMAP: Readonly<Record<ShortcutAction, Shortcuts>> = {
  previous: [{ key: 'ArrowLeft', modifier: 'none' }],
  next: [{ key: 'ArrowRight', modifier: 'none' }],
  close: [{ key: 'Escape', modifier: 'none' }],
  // ⌫ and ⌘⌫ too: a Mac keyboard sends Delete only with Fn, and ⌘⌫ moves to
  // the trash in Finder. The viewer has no text field, so ⌫ means nothing else.
  reject: [
    { key: 'Delete', modifier: 'none' },
    { key: 'Backspace', modifier: 'none' },
    { key: 'Backspace', modifier: 'primary' },
  ],
  accept: [{ key: 'a', modifier: 'none' }],
  undo: [{ key: 'z', modifier: 'primary' }],
  zoomIn: [{ key: '+', modifier: 'none' }],
  zoomOut: [{ key: '-', modifier: 'none' }],
  zoomFit: [{ key: '0', modifier: 'none' }],
  zoomActual: [{ key: '1', modifier: 'none' }],
  panLeft: [{ key: 'ArrowLeft', modifier: 'shift' }],
  panRight: [{ key: 'ArrowRight', modifier: 'shift' }],
  panUp: [{ key: 'ArrowUp', modifier: 'shift' }],
  panDown: [{ key: 'ArrowDown', modifier: 'shift' }],
  refresh: [{ key: 'F5', modifier: 'none' }],
  // The Menu key opens a context menu by itself (a `contextmenu` event).
  menu: [{ key: 'F10', modifier: 'shift' }],
  menuUp: [{ key: 'ArrowUp', modifier: 'none' }],
  menuDown: [{ key: 'ArrowDown', modifier: 'none' }],
  // „Podziel serię przed tym zdjęciem” and „Wyjmij z serii” (P, W).
  cutSeries: [{ key: 'p', modifier: 'none' }],
  removeFromSeries: [{ key: 'w', modifier: 'none' }],
};

/**
 * Whether Shift is as `shortcut` needs it. A printable character ignores
 * Shift, because Shift is part of typing it (`+` is Shift+`=` on many
 * layouts); a named key such as `ArrowLeft` needs Shift exactly when the
 * shortcut has it.
 */
function shiftMatches(event: KeyboardEvent, shortcut: Shortcut): boolean {
  if (shortcut.modifier === 'shift') return event.shiftKey;
  return shortcut.key.length === 1 || !event.shiftKey;
}

/** Whether `event` is the key combination `shortcut`. */
export function matches(event: KeyboardEvent, shortcut: Shortcut): boolean {
  const primary = event.ctrlKey || event.metaKey;
  if (primary !== (shortcut.modifier === 'primary')) return false;
  if (!shiftMatches(event, shortcut)) return false;
  return event.key.toLowerCase() === shortcut.key.toLowerCase();
}

/** Whether `event` is one of the shortcuts of `action`. */
export function isShortcutOf(event: KeyboardEvent, action: ShortcutAction): boolean {
  return KEYMAP[action].some((shortcut) => matches(event, shortcut));
}

/** The action among `actions` that `event` is a shortcut of, if any. */
export function actionOf(
  event: KeyboardEvent,
  actions: readonly ShortcutAction[],
): ShortcutAction | undefined {
  return actions.find((action) => isShortcutOf(event, action));
}

/**
 * Actions that a held key (auto-repeat) does not repeat: each press does one.
 * Rejecting and undoing move files, so holding Delete or ⌫ must not reject photo
 * after photo; holding A would toggle the mark on and off; closing twice
 * would fail; each refresh walks the whole folder; a held Shift+F10 would
 * open the menu again and again; a held P or W would cut or take out photo
 * after photo.
 */
const ONCE_PER_PRESS: ReadonlySet<ShortcutAction> = new Set([
  'reject',
  'accept',
  'undo',
  'close',
  'refresh',
  'menu',
  'cutSeries',
  'removeFromSeries',
]);

/** Whether a key held down repeats `action`. */
export function repeatsWhenHeld(action: ShortcutAction): boolean {
  return !ONCE_PER_PRESS.has(action);
}
