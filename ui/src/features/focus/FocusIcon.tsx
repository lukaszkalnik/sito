import type { FocusMark } from './api';

/**
 * The icon of a focus mark, drawn in the current text colour: a focus
 * frame with a dot for the sharpest photo, a blurred dot for a less sharp
 * one. Decoration; the element around it names the mark.
 */
export function FocusIcon({ mark, size = 14 }: { mark: FocusMark; size?: number }) {
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
      <path
        d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      {mark === 'sharpest' ? (
        <circle cx="12" cy="12" r="3" fill="currentColor" />
      ) : (
        <circle
          cx="12"
          cy="12"
          r="3.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeDasharray="2 1.6"
        />
      )}
    </svg>
  );
}
