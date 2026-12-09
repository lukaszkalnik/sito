import type { FocusMark } from './api';

/** Translation keys of each mark's name and tooltip. */
export const FOCUS_TEXTS: Readonly<Record<FocusMark, { label: string; hint: string }>> = {
  sharpest: { label: 'focus.sharpest', hint: 'focus.sharpestHint' },
  lessSharp: { label: 'focus.lessSharp', hint: 'focus.lessSharpHint' },
};
