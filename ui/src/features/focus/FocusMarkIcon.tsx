import { useTranslation } from 'react-i18next';

import type { FocusMark } from './api';
import { FocusIcon } from './FocusIcon';
import { FOCUS_TEXTS } from './focusTexts';
import './FocusMarkIcon.css';

/** The small icon of a photo's focus mark on a grid tile or strip thumbnail. */
export function FocusMarkIcon({ mark }: { mark: FocusMark }) {
  const { t } = useTranslation();
  const { label, hint } = FOCUS_TEXTS[mark];
  return (
    <span
      className={`focus-mark focus-mark--${mark}`}
      role="img"
      aria-label={t(label)}
      title={t(hint)}
    >
      <FocusIcon mark={mark} size={13} />
    </span>
  );
}
