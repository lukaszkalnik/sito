import { type Ref, useEffect, useRef } from 'react';
import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';

import { EditedIcon } from '../series-edit/EditedIcon';
import type { TimelineEntry } from '../timeline/api';
import { menuRequest, type MenuRequest } from '../timeline/menuRequest';
import { thumbnailUrl } from '../timeline/thumbnails';
import { AcceptedBadge } from '../accept/AcceptedBadge';
import type { FocusMark, FocusMarks } from '../focus/api';
import { FocusMarkIcon } from '../focus/FocusMarkIcon';

const NONE: ReadonlySet<number> = new Set();
const NO_MARKS: FocusMarks = new Map();

/** Translation keys of a strip item's name by its focus mark, without and with the accepted mark. */
const ITEM_LABELS: Readonly<Record<FocusMark | 'none', readonly [string | null, string]>> = {
  none: [null, 'accept.stripItem'],
  sharpest: ['focus.sharpestStripItem', 'focus.acceptedSharpestStripItem'],
  lessSharp: ['focus.lessSharpStripItem', 'focus.acceptedLessSharpStripItem'],
};

/** The accessible name of a strip item: the file name with its marks. */
function itemLabel(t: TFunction, name: string, accepted: boolean, focus: FocusMark | null): string {
  const key = ITEM_LABELS[focus ?? 'none'][accepted ? 1 : 0];
  return key === null ? name : t(key, { name });
}

/** The class of a strip item. */
function itemClass(current: boolean, pulsed: boolean): string {
  return [
    'viewer-strip-item',
    current && 'viewer-strip-item--current',
    pulsed && 'viewer-strip-item--pulsed',
  ]
    .filter(Boolean)
    .join(' ');
}

interface StripItemProps {
  member: TimelineEntry;
  current: boolean;
  scanId: number;
  accepted: boolean;
  focus: FocusMark | null;
  pulsed: boolean;
  onShow: (id: number) => void;
  onMenu: (request: MenuRequest) => void;
}

/** One thumbnail of the strip. */
function StripItem({
  member,
  current,
  scanId,
  accepted,
  focus,
  pulsed,
  onShow,
  onMenu,
  ref,
}: StripItemProps & { ref?: Ref<HTMLButtonElement> }) {
  const { t } = useTranslation();
  return (
    <button
      ref={ref}
      type="button"
      className={itemClass(current, pulsed)}
      aria-label={itemLabel(t, member.name, accepted, focus)}
      aria-current={current ? 'true' : undefined}
      onClick={() => onShow(member.id)}
      onContextMenu={(event) => {
        event.preventDefault();
        onMenu(menuRequest({ kind: 'photo', id: member.id }, event));
      }}
    >
      <img src={thumbnailUrl(scanId, member.id)} alt="" />
      {accepted && <AcceptedBadge />}
      {focus !== null && (
        <span className="viewer-strip-focus">
          <FocusMarkIcon mark={focus} />
        </span>
      )}
    </button>
  );
}

interface SeriesStripProps {
  members: readonly TimelineEntry[];
  currentId: number;
  scanId: number;
  acceptedIds: ReadonlySet<number>;
  focusMarks?: FocusMarks;
  pulsedIds?: ReadonlySet<number>;
  /** Whether the series was edited by hand. */
  edited: boolean;
  onShow: (id: number) => void;
  onMenu: (request: MenuRequest) => void;
}

/**
 * Thumbnails of the series of the photo shown, with the current one, the
 * accepted ones and the focus marks marked, and the `pulsedIds` pointed out
 * with a few pulses.
 * A series edited by hand starts with the pencil; a right-click (or the Menu
 * key) on a thumbnail asks for the edit menu of that photo.
 */
export function SeriesStrip({
  members,
  currentId,
  scanId,
  acceptedIds,
  focusMarks = NO_MARKS,
  pulsedIds = NONE,
  edited,
  onShow,
  onMenu,
}: SeriesStripProps) {
  const { t } = useTranslation();
  const currentRef = useRef<HTMLButtonElement>(null);
  // Stepping through a long series would otherwise leave the strip behind.
  useEffect(() => {
    currentRef.current?.scrollIntoView({ inline: 'nearest', block: 'nearest' });
  }, [currentId]);
  return (
    <nav className="viewer-strip" aria-label={t('viewer.series')}>
      {edited && (
        <span className="viewer-strip-edited">
          <EditedIcon />
        </span>
      )}
      {members.map((member) => {
        const current = member.id === currentId;
        return (
          <StripItem
            key={member.id}
            ref={current ? currentRef : undefined}
            member={member}
            current={current}
            scanId={scanId}
            accepted={acceptedIds.has(member.id)}
            focus={focusMarks.get(member.id) ?? null}
            pulsed={pulsedIds.has(member.id)}
            onShow={onShow}
            onMenu={onMenu}
          />
        );
      })}
    </nav>
  );
}
