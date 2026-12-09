import { useTranslation } from 'react-i18next';

import type { FocusMark } from './api';
import { FocusIcon } from './FocusIcon';
import { FOCUS_TEXTS } from './focusTexts';
import './FocusBadge.css';

/** The focus mark of the photo shown, as a badge in the viewer bar. */
export function FocusBadge({ mark }: { mark: FocusMark }) {
  const { t } = useTranslation();
  const { label, hint } = FOCUS_TEXTS[mark];
  return (
    <span className={`focus-badge focus-badge--${mark}`} title={t(hint)}>
      <FocusIcon mark={mark} size={12} />
      {t(label)}
    </span>
  );
}
