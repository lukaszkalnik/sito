import type { CacheMock } from './cache-mock';

// What the mocked Tauri backend answers: the options of `mockTauri`.

type Progress =
  { phase: 'searching'; found: number } | { phase: 'reading'; done: number; total: number };

interface Summary {
  scanId: number;
  photosFound: number;
  unreadableEntries: number;
  withoutDate: number;
  refreshing?: boolean;
}

/** Series as ranges of display positions, as `get_series` returns them. */
type SeriesRanges = { start: number; len: number; label?: unknown; edited?: boolean }[];

/** Canned backend answers for one test. */
export interface TauriMock {
  /** Folder returned by the folder dialog, or `null` for "cancelled". */
  pickedFolder: string | null;
  /** Progress messages sent before `start_scan` resolves. */
  scanProgress: Progress[];
  /** Result of `start_scan`, or an error object it rejects with. */
  scanResult: { ok: Summary } | { err: { code: string } };
  /**
   * Whether `start_scan` waits after its progress until the test calls
   * {@link releaseScan}, so the scanning state can be checked however slow
   * the machine is. Default: it waits 300 ms.
   */
  scanHeld?: boolean;
  /**
   * Timeline returned by `get_timeline`: either explicit entries or a
   * generated one with `count` photos, one every `stepSeconds`, newest first
   * starting at `newest` (local ISO time).
   */
  timeline?:
    | { entries: unknown[] }
    | {
        count: number;
        newest: string;
        stepSeconds: number;
        /** Repeating gaps in seconds between neighbours; overrides `stepSeconds`. */
        stepPattern?: number[];
        fileDateEvery?: number;
      };
  /**
   * Series returned by `get_series`: explicit ranges, generated as a series
   * of `size` photos starting at every `every`-th photo, or `'byGap'` to group
   * the timeline by the requested gap like the backend does. Default: none.
   */
  series?: SeriesRanges | { every: number; size: number } | 'byGap';
  /**
   * What each `edit_series` call leads to, in turn: the series and the
   * pinned single photos (display positions) `get_series` returns from then
   * on, and the ids `undo` reports as changed when it takes the edit back
   * (default: the edit's photo). An edit beyond the list fails with
   * `seriesChanged`. Undoing an edit brings back the series before it.
   */
  seriesEdits?: { series: SeriesRanges; pinned?: number[]; changed?: number[] }[];
  /**
   * Display order returned by `get_series` (indices of the timeline entries).
   * Default: the timeline order.
   */
  order?: number[];
  /** Request returned by `current_viewer_request` in the viewer window. Default: none. */
  viewerRequest?: { id: number; scanId: number; mode: 'series' | 'all'; gap: number };
  /** Fields replacing those of the photo shown by `get_viewer_photo`. Default: none. */
  viewerEntry?: {
    name?: string;
    relativeDir?: string;
    timeSource?: 'exif' | 'file' | 'takeout' | 'takeoutCorrected';
  };
  /**
   * The analysis pass: edge widths (hundredths of a pixel) by photo id, from
   * which `get_focus_marks` marks the series like the backend does (photos
   * without a width count as unjudged). With `measuredAfterMs` the widths
   * arrive that long after `start_scan`, with `analysis-progress` (series
   * photos at the default gap) halfway and then, and `focus-marks-changed`.
   * Default: nothing measured.
   */
  focus?: { widths: Record<number, number>; measuredAfterMs?: number };
  /** Ids of photos already accepted. Default: none. */
  accepted?: number[];
  /** Ids of photos already rejected (and undoable), oldest first. Default: none. */
  rejected?: number[];
  /**
   * Series edits made before (e.g. in the other window), undoable after the
   * `rejected` ones, oldest first: undoing one reports `changed` and brings
   * back `seriesBefore`. Default: none.
   */
  madeEdits?: { edit: string; photo: number; changed: number[]; seriesBefore: SeriesRanges }[];
  /** Ids among `rejected` that went into the trash. Default: none. */
  trashed?: number[];
  /** Whether undo can restore from the trash (not on macOS). Default: `supported`. */
  trashRestore?: 'supported' | 'unsupported';
  /**
   * A background refresh after `start_scan` (when its summary says
   * `refreshing`): `scan-refreshed` with `summary` after `afterMs`.
   */
  refresh?: { summary: Summary; afterMs: number };
  /**
   * Reading EXIF in the background after `start_scan`: one `scan-completing`
   * event per step (for the scan's id), `everyMs` apart.
   */
  completing?: { steps: { done: number; total: number }[]; everyMs: number };
  /**
   * Newer version returned by `check_for_update` (the running one is 0.9.0).
   * Default: none. `install_update` streams `installProgress`, then never
   * returns, like the app that the installer closes.
   */
  update?: { version: string; notes: string | null; install: 'inApp' | 'manual' };
  /** Progress messages streamed by `install_update`. Default: none. */
  installProgress?: unknown[];
  /** Error thrown by `open_release_page`. Default: none, the page opens. */
  openReleasePageError?: { code: string };
  /** What `check_photo_file` says is gone of a photo. Default: nothing (`null`). */
  vanished?: 'photo' | 'folder';
  /** The language `get_language` returns. Default: Polish (`pl-PL`), following the system. */
  language?: { language: 'pl' | 'en' | 'de'; locale: string; choice: string };
  /**
   * The rejected folder already in the gallery, which `reject_photo` reports
   * rejections into. Default: none, so a new one is named in the `language`.
   */
  rejectedFolder?: string;
  /**
   * The cache settings: `get_cache_settings` returns `settings` (default:
   * Windows, the default folder, 500 MB), `measure_cache` the `size` in bytes,
   * and `move_cache` streams `moveProgress`, `stepMs` apart, then resolves.
   */
  cache?: CacheMock;
}
