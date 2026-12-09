import { type MouseEvent, type SyntheticEvent, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { onFirstClick } from '../../clicks/firstClick';
import { AcceptedBadge } from '../accept/AcceptedBadge';
import type { FocusMark } from '../focus/api';
import { FocusMarkIcon } from '../focus/FocusMarkIcon';
import { PinnedBadge } from '../series-edit/EditedIcon';
import type { TimelineEntry } from './api';
import { FORMAT_BADGES } from './formatBadges';
import { menuRequest, type MenuRequest } from './menuRequest';
import type { RevealReason } from './reveal';
import { thumbnailUrl } from './thumbnails';
import { timeOf } from './format';
import { rememberLoaded, shapeFrom, shapeOf, type ThumbnailShape } from './loadedThumbnails';
import { useThumbnailTurn } from './useThumbnailTurn';

type ThumbnailStatus = 'loading' | 'loaded' | 'error';

/** How loading the thumbnail at `src` ended; an error at timeline `revision`. */
type ThumbnailResult =
  | { src: string; status: 'loaded'; shape: ThumbnailShape }
  | { src: string; status: 'error'; revision: number };

interface TimelineTileProps {
  entry: TimelineEntry;
  scanId: number;
  /** Show the photo's folder, to tell same-named photos from different folders apart. */
  showFolder: boolean;
  /** Opens the photo full size. */
  onOpen: (entry: TimelineEntry) => void;
  /** Briefly marked for this reason, e.g. right after it was restored; `null` when not. */
  highlight?: RevealReason | null;
  /** Framed while the viewer shows it. */
  followed?: boolean;
  /** Marked with a check: the user accepted it. */
  accepted?: boolean;
  /** Marked with a pencil: taken out of its series by hand. */
  pinned?: boolean;
  /** The photo's focus mark within its series, if any. */
  focus?: FocusMark | null;
  /**
   * Counts the timeline's changes. A thumbnail that failed loads again when
   * it changes, e.g. once a refresh found the photo's file at its new place.
   */
  revision?: number;
  /** Opens the photo's context menu; without it the tile has none of its own. */
  onMenu?: (request: MenuRequest) => void;
}

/**
 * Load status of the thumbnail at `src`, and the handlers that update it. A
 * thumbnail seen before is cached by the webview, so it counts as loaded (and
 * `instant`) at once. A failure counts until the timeline `revision`
 * changes; `attempt` changes with each new try, so the tile queues for a
 * turn again.
 */
function useThumbnailStatus(src: string, revision: number) {
  // Remembers which URL the status belongs to, so a reused tile starts fresh.
  const [result, setResult] = useState<ThumbnailResult | null>(null);
  const [attempt, setAttempt] = useState(revision);
  if (result?.status === 'error' && result.src === src && result.revision !== revision) {
    // Adjusting state while rendering: React re-renders at once with the reset.
    setResult(null);
    setAttempt(revision);
  }
  const remembered = shapeOf(src);
  const instant = remembered !== undefined;
  const current = result?.src === src ? result : null;
  const status: ThumbnailStatus = current ? current.status : instant ? 'loaded' : 'loading';
  const shape = (current?.status === 'loaded' ? current.shape : remembered) ?? 'landscape';
  const onLoad = (event: SyntheticEvent<HTMLImageElement>) => {
    const image = event.currentTarget;
    const loadedShape = shapeFrom(image.naturalWidth, image.naturalHeight);
    rememberLoaded(src, loadedShape);
    setResult({ src, status: 'loaded', shape: loadedShape });
  };
  const onError = () => setResult({ src, status: 'error', revision });
  return { status, shape, instant, attempt, onLoad, onError };
}

/** Icon shown in place of a thumbnail that could not be loaded. */
function BrokenThumbnail() {
  const { t } = useTranslation();
  return (
    <svg
      className="timeline-tile-broken"
      role="img"
      aria-label={t('timeline.thumbnailError')}
      viewBox="0 0 24 24"
      width="24"
      height="24"
    >
      <title>{t('timeline.thumbnailError')}</title>
      <path
        d="M4 5h16v14H4zM4 15l5-5 4 4 2-2 5 5M3 3l18 18"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

/** Capture time, file name and (optionally) folder below a thumbnail. */
function TileCaption({ entry, showFolder }: { entry: TimelineEntry; showFolder: boolean }) {
  const { t } = useTranslation();
  return (
    <span className="timeline-tile-caption">
      <span className="timeline-tile-time">{timeOf(entry.takenAt)}</span>
      <span className="timeline-tile-name">{entry.name}</span>
      {showFolder && (
        <span className="timeline-tile-folder" data-testid="timeline-tile-folder">
          <bdi>{entry.relativeDir || t('timeline.rootFolder')}</bdi>
        </span>
      )}
    </span>
  );
}

/** How a tile looks besides its thumbnail. */
interface TileLook {
  status: ThumbnailStatus;
  shape: ThumbnailShape;
  instant: boolean;
  highlight: RevealReason | null;
  followed: boolean;
  accepted: boolean;
}

/** The CSS classes of a tile. */
function tileClass({ status, shape, instant, highlight, followed, accepted }: TileLook): string {
  return [
    'timeline-tile',
    `timeline-tile--${status}`,
    shape === 'portrait' && 'timeline-tile--portrait',
    instant && 'timeline-tile--instant',
    highlight !== null && 'timeline-tile--highlighted',
    highlight === 'viewerClosed' && 'timeline-tile--highlighted-long',
    followed && 'timeline-tile--followed',
    accepted && 'timeline-tile--accepted',
  ]
    .filter(Boolean)
    .join(' ');
}

/** The badges in the top-right corner: format, file date and focus mark. */
function TileBadges({ entry, focus }: { entry: TimelineEntry; focus: FocusMark | null }) {
  const { t } = useTranslation();
  const format = FORMAT_BADGES[entry.format];
  const fileDate = entry.timeSource === 'file';
  if (format === null && !fileDate && focus === null) return null;
  return (
    <span className="timeline-tile-badges">
      {format !== null && <span className="timeline-tile-badge">{t(format)}</span>}
      {fileDate && (
        <span className="timeline-tile-badge" title={t('timeline.fileDateHint')}>
          {t('timeline.fileDate')}
        </span>
      )}
      {focus !== null && <FocusMarkIcon mark={focus} />}
    </span>
  );
}

/** The thumbnail's load handlers: loaded or failed, the turn passes on. */
function passingTurn(
  finished: () => void,
  onLoad: (event: SyntheticEvent<HTMLImageElement>) => void,
  onError: () => void,
) {
  return {
    onLoad: (event: SyntheticEvent<HTMLImageElement>) => {
      finished();
      onLoad(event);
    },
    onError: () => {
      finished();
      onError();
    },
  };
}

/** One photo on the timeline: its thumbnail with capture time, file name and folder. */
export function TimelineTile({
  entry,
  scanId,
  showFolder,
  onOpen,
  highlight = null,
  followed = false,
  accepted = false,
  pinned = false,
  focus = null,
  revision = 0,
  onMenu,
}: TimelineTileProps) {
  const tileRef = useRef<HTMLLIElement>(null);
  const src = thumbnailUrl(scanId, entry.id);
  const { status, shape, instant, attempt, onLoad, onError } = useThumbnailStatus(src, revision);
  const { turn, finished } = useThumbnailTurn(tileRef, src, attempt);

  return (
    <li
      ref={tileRef}
      className={tileClass({ status, shape, instant, highlight, followed, accepted })}
      aria-current={followed ? 'true' : undefined}
      data-shape={shape}
      title={entry.relativePath}
      data-testid="timeline-tile"
      onContextMenu={onMenu && photoMenu(entry.id, onMenu)}
    >
      {(turn || instant) && status !== 'error' && (
        <img
          className="timeline-tile-image"
          src={src}
          alt=""
          decoding={instant ? 'sync' : 'async'}
          {...passingTurn(finished, onLoad, onError)}
        />
      )}
      {status === 'error' && <BrokenThumbnail />}
      <TileCaption entry={entry} showFolder={showFolder} />
      <TileBadges entry={entry} focus={focus} />
      <TileMarks accepted={accepted} pinned={pinned} />
      <OpenButton entry={entry} onOpen={onOpen} />
    </li>
  );
}

/** The marks of the user's decisions on a tile: accepted, taken out of its series. */
function TileMarks({ accepted, pinned }: { accepted: boolean; pinned: boolean }) {
  return (
    <>
      {accepted && <AcceptedBadge />}
      {pinned && <PinnedBadge />}
    </>
  );
}

/** Opens the context menu of photo `id` instead of the webview's own. */
function photoMenu(id: number, onMenu: (request: MenuRequest) => void) {
  return (event: MouseEvent<HTMLLIElement>) => {
    event.preventDefault();
    onMenu(menuRequest({ kind: 'photo', id }, event));
  };
}

/** Covers the whole tile, so a click or Enter anywhere opens the photo. */
function OpenButton({
  entry,
  onOpen,
}: {
  entry: TimelineEntry;
  onOpen: (entry: TimelineEntry) => void;
}) {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      className="timeline-tile-open"
      aria-label={t('timeline.open', { name: entry.name })}
      onClick={onFirstClick(() => onOpen(entry))}
    />
  );
}
