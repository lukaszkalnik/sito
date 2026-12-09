import type { Ref } from 'react';
import { useTranslation } from 'react-i18next';

import { onFirstClick } from '../../clicks/firstClick';
import '../../controls/controls.css';
import { AcceptButton } from '../accept/AcceptButton';
import type { FocusMarks } from '../focus/api';
import type { UndoState } from '../reject/api';
import type { RejectDestination } from '../reject/destination';
import { DestinationIcon } from '../reject/DestinationIcon';
import { UndoButton } from '../reject/UndoButton';
import { EditIcon } from '../series-edit/EditedIcon';
import type { TimelineEntry } from '../timeline/api';
import type { PhotoDetails } from './api';
import { CloseIcon } from './CloseIcon';
import { PhotoInfo } from './PhotoInfo';
import './ViewerBar.css';

/** What the viewer bar shows and does. */
export interface ViewerBarProps {
  onClose: () => void;
  /** Rejects the shown photo. */
  onReject: () => void;
  /** Where „Odrzuć” moves the photo, shown by its icon and tooltip. */
  rejectTo: RejectDestination;
  /** The accepted photos of the scan, marked in the bar and the series strip. */
  acceptedIds: ReadonlySet<number>;
  /** The focus marks of the scan's series photos, shown in the bar and the series strip. */
  focusMarks?: FocusMarks;
  /** Accepts the shown photo, or takes its mark off. */
  onToggleAccept: () => void;
  /** What "Cofnij" can undo. */
  undoState: UndoState;
  onUndo: () => void;
  /** Opens the edit menu below the given button; `null` when the photo has no edit to offer. */
  onEditSeries: ((anchor: HTMLElement) => void) | null;
  /** The „Edytuj serię” button, where Shift+F10 opens the menu. */
  editButtonRef?: Ref<HTMLButtonElement>;
}

/** „Edytuj serię”: an icon-only button opening the edit menu, disabled with nothing to edit. */
function EditSeriesButton({
  onEditSeries,
  editButtonRef,
}: Pick<ViewerBarProps, 'onEditSeries' | 'editButtonRef'>) {
  const { t } = useTranslation();
  return (
    <button
      ref={editButtonRef}
      type="button"
      className="control-icon-button"
      aria-label={t('viewer.editSeries')}
      aria-haspopup="menu"
      title={t('viewer.editSeriesHint')}
      disabled={onEditSeries === null}
      onClick={(event) => onEditSeries?.(event.currentTarget)}
    >
      <EditIcon />
    </button>
  );
}

/** Translation keys of the „Odrzuć” tooltip, per destination. */
const REJECT_HINT_KEYS: Readonly<Record<RejectDestination, string>> = {
  folder: 'reject.hint',
  trash: 'reject.hintTrash',
};

/** „Odrzuć”, with the icon of where it moves the photo: the folder or the trash. */
function RejectButton({ rejectTo, onReject }: Pick<ViewerBarProps, 'rejectTo' | 'onReject'>) {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      className="viewer-reject"
      title={t(REJECT_HINT_KEYS[rejectTo])}
      onClick={onFirstClick(onReject)}
    >
      <DestinationIcon destination={rejectTo} />
      <span className="bar-button-label">{t('reject.button')}</span>
    </button>
  );
}

/** The photo's info, with the edit, accept, reject, undo and close buttons. */
export function ViewerBar({
  entry,
  details,
  acceptedIds,
  focusMarks,
  onToggleAccept,
  onReject,
  rejectTo,
  undoState,
  onUndo,
  onClose,
  onEditSeries,
  editButtonRef,
  pinned,
}: { entry: TimelineEntry; details: PhotoDetails; pinned: boolean } & ViewerBarProps) {
  const { t } = useTranslation();
  return (
    <header className="viewer-bar">
      <PhotoInfo
        entry={entry}
        details={details}
        pinned={pinned}
        focus={focusMarks?.get(entry.id) ?? null}
      />
      <EditSeriesButton onEditSeries={onEditSeries} editButtonRef={editButtonRef} />
      <AcceptButton accepted={acceptedIds.has(entry.id)} onToggle={onToggleAccept} />
      <RejectButton rejectTo={rejectTo} onReject={onReject} />
      <UndoButton className="control-icon-button" state={undoState} onUndo={onUndo} />
      <button
        type="button"
        className="control-icon-button"
        aria-label={t('viewer.close')}
        title={t('viewer.closeHint')}
        onClick={onFirstClick(onClose)}
      >
        <CloseIcon />
      </button>
    </header>
  );
}
