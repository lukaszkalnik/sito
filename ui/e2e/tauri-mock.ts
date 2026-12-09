import type { Page } from '@playwright/test';

import { mockCache } from './cache-mock';
import type { TauriMock } from './tauri-mock-options';

export type { TauriMock } from './tauri-mock-options';

/** Commands the page invoked, with their arguments, for assertions. */
export async function invokedCommands(page: Page): Promise<{ cmd: string; args: unknown }[]> {
  return page.evaluate(
    () => (window as unknown as { __invoked: { cmd: string; args: unknown }[] }).__invoked,
  );
}

/** Sends an event to the page, like a click on a native menu item or a message from the viewer. */
/** Lets a `start_scan` held by {@link TauriMock.scanHeld} finish. */
export async function releaseScan(page: Page): Promise<void> {
  await page.evaluate(() => (window as unknown as { __releaseScan: () => void }).__releaseScan());
}

export async function emitTauriEvent(
  page: Page,
  event: string,
  payload: unknown = null,
): Promise<void> {
  await page.evaluate(
    ([name, data]) =>
      (
        window as unknown as { __emitTauriEvent: (event: string, payload: unknown) => void }
      ).__emitTauriEvent(name as string, data),
    [event, payload] as const,
  );
}

/**
 * Installs a fake `window.__TAURI_INTERNALS__` so the UI runs in a plain
 * browser against canned command results instead of the Rust backend.
 */
export async function mockTauri(page: Page, mock: TauriMock): Promise<void> {
  await mockCache(page, mock.cache);
  await page.addInitScript((m: TauriMock) => {
    const callbacks = new Map<number, (payload: unknown) => void>();
    let nextId = 1;
    // Resolved by `releaseScan`, for a `start_scan` held by `scanHeld`.
    let releaseScan: () => void = () => {};
    const scanReleased = new Promise<void>((resolve) => (releaseScan = resolve));

    const pad = (n: number) => String(n).padStart(2, '0');
    const localIso = (d: Date) =>
      `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T` +
      `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;

    // Ids of rejected photos, newest last.
    const rejected: number[] = [...(m.rejected ?? [])];
    // Ids of photos rejected into the trash.
    const trashed = new Set<number>(m.trashed ?? []);
    // Display positions of the photos pinned on their own by the last edit.
    let pinned: number[] = [];
    let editsMade = 0;
    type Undoable =
      | { kind: 'reject'; id: number }
      | {
          kind: 'edit';
          edit: string;
          photo: number;
          changed: number[];
          before: { series: TauriMock['series']; pinned: number[] };
        };
    // What "Cofnij" undoes, newest last: rejections and edits in one history.
    const history: Undoable[] = [
      ...rejected.map((id): Undoable => ({ kind: 'reject', id })),
      ...(m.madeEdits ?? []).map(({ seriesBefore, ...made }): Undoable => ({
        kind: 'edit',
        ...made,
        before: { series: seriesBefore, pinned: [] },
      })),
    ];
    /** The newest action undo may offer, like the backend's `last_undoable`. */
    const undoableIndex = () =>
      history.findLastIndex(
        (action) =>
          action.kind === 'edit' || m.trashRestore !== 'unsupported' || !trashed.has(action.id),
      );
    /** The backend's `UndoStateDto`. */
    const undoState = () => {
      if (undoableIndex() >= 0) return { kind: 'available' };
      return { kind: history.length > 0 ? 'trashOnly' : 'none' };
    };
    /** Undoes `action`, like the backend's `undo`. */
    const undoAction = (action: Undoable) => {
      if (action.kind === 'reject') {
        rejected.splice(rejected.indexOf(action.id), 1);
        trashed.delete(action.id);
        return { kind: 'rejection', id: action.id, name: nameOf(action.id), restoredName: null };
      }
      m.series = action.before.series;
      pinned = action.before.pinned;
      return {
        kind: 'edit',
        edit: action.edit,
        name: nameOf(action.photo),
        changed: action.changed,
      };
    };
    // Ids of accepted photos.
    const accepted = new Set<number>(m.accepted ?? []);
    // Whether the widths of `m.focus` are measured yet.
    let measured = m.focus !== undefined && m.focus.measuredAfterMs === undefined;
    // Event name → callback ids registered with `listen`.
    const listeners = new Map<string, number[]>();
    const emit = (event: string, payload: unknown = null) =>
      (listeners.get(event) ?? []).forEach((handler) =>
        callbacks.get(handler)?.({ event, id: 0, payload }),
      );

    /** The timeline as the backend returns it: without rejected photos. */
    function timeline(): unknown[] {
      return allPhotos().filter((photo) => !rejected.includes((photo as { id: number }).id));
    }

    function nameOf(id: number): string {
      const photo = allPhotos().find((p) => (p as { id: number }).id === id) as { name: string };
      return photo.name;
    }

    function allPhotos(): unknown[] {
      const t = m.timeline;
      if (!t) return [];
      if ('entries' in t) return t.entries;
      const newest = new Date(t.newest).getTime();
      const pattern = t.stepPattern ?? [t.stepSeconds];
      let offset = 0;
      return Array.from({ length: t.count }, (_, i) => {
        if (i > 0) offset += pattern[(i - 1) % pattern.length] * 1000;
        return {
          id: i,
          name: `IMG_${String(t.count - i).padStart(5, '0')}.jpg`,
          relativeDir: 'Camera',
          relativePath: `Camera\\IMG_${String(t.count - i).padStart(5, '0')}.jpg`,
          takenAt: localIso(new Date(newest - offset)),
          timeSource: t.fileDateEvery !== undefined && i % t.fileDateEvery === 0 ? 'file' : 'exif',
          format: 'jpeg',
        };
      });
    }

    /** Mirrors `find_time_series` in core: EXIF-dated neighbours at most the gap apart. */
    function seriesByGap(gapSeconds: number): unknown[] {
      // Like the backend: series are found including rejected photos and keep
      // their shape while any of their photos is left.
      const entries = allPhotos() as { id: number; takenAt: string; timeSource: string }[];
      const keptBefore = [0];
      entries.forEach((e, i) =>
        keptBefore.push((keptBefore[i] ?? 0) + (rejected.includes(e.id) ? 0 : 1)),
      );
      return findSeries(entries, gapSeconds)
        .map(({ start, len }) => ({
          start: keptBefore[start] ?? 0,
          len: (keptBefore[start + len] ?? 0) - (keptBefore[start] ?? 0),
        }))
        .filter((s) => s.len > 0);
    }

    function findSeries(
      entries: { takenAt: string; timeSource: string }[],
      gapSeconds: number,
    ): { start: number; len: number }[] {
      const result = [];
      let start = 0;
      for (let i = 1; i <= entries.length; i++) {
        const newer = entries[i - 1];
        const older = entries[i];
        const together =
          older !== undefined &&
          newer.timeSource !== 'file' &&
          older.timeSource !== 'file' &&
          new Date(newer.takenAt).getTime() - new Date(older.takenAt).getTime() <=
            gapSeconds * 1000;
        if (!together) {
          if (i - start >= 2) result.push({ start, len: i - start });
          start = i;
        }
      }
      return result;
    }

    function series(gapSeconds: number): unknown[] {
      const s = m.series;
      if (!s) return [];
      if (s === 'byGap') return seriesByGap(gapSeconds);
      if (Array.isArray(s)) return s;
      const count = timeline().length;
      const result = [];
      for (let start = 0; start + s.size <= count; start += s.every) {
        result.push({ start, len: s.size });
      }
      return result;
    }

    /** Mirrors `focus_marks` in core: drop threshold 1.35, tie tolerance 1.05. */
    function focusMarks(gapSeconds: number): { sharpest: number[]; lessSharp: number[] } {
      const marks = { sharpest: [] as number[], lessSharp: [] as number[] };
      const widths = measured ? (m.focus?.widths ?? {}) : {};
      const entries = timeline() as { id: number }[];
      for (const { start, len } of series(gapSeconds) as { start: number; len: number }[]) {
        const judged = entries
          .slice(start, start + len)
          .map((e) => e.id)
          .filter((id) => widths[id] !== undefined);
        if (judged.length < 2) continue;
        const narrowest = Math.min(...judged.map((id) => widths[id]));
        const less = judged.filter((id) => widths[id] * 100 >= narrowest * 135);
        if (less.length === 0) continue;
        marks.sharpest.push(...judged.filter((id) => widths[id] * 100 <= narrowest * 105));
        marks.lessSharp.push(...less);
      }
      return marks;
    }

    /** Runs the mocked analysis pass of scan `scanId`: progress, then the widths. */
    function analyse(scanId: number) {
      const after = m.focus?.measuredAfterMs;
      if (after === undefined) return;
      const total = (series(10) as { len: number }[]).reduce((sum, s) => sum + s.len, 0);
      // Halfway, so the main window listens already.
      setTimeout(() => emit('analysis-progress', { scanId, done: 0, total }), after / 2);
      setTimeout(() => {
        measured = true;
        emit('analysis-progress', { scanId, done: total, total });
        emit('focus-marks-changed', scanId);
      }, after);
    }

    /** Mirrors `get_viewer_photo`: the photo with its series and the way on (ids). */
    function viewerPhoto(request: { id: number; mode: string; gap: number }): unknown {
      const entries = timeline() as { id: number }[];
      const ranges = series(request.gap) as { start: number; len: number }[];
      const position = entries.findIndex((e) => e.id === request.id);
      if (position < 0) return { kind: 'missing' };
      const order =
        request.mode === 'all'
          ? entries.map((_, i) => i)
          : ranges.flatMap((s) => Array.from({ length: s.len }, (_, i) => s.start + i));
      const previous = order.filter((p) => p < position).at(-1);
      const next = order.find((p) => p > position);
      const own = ranges.find((s) => position >= s.start && position < s.start + s.len);
      let after = next ?? previous;
      if (own && own.len > 1) {
        after = position + 1 < own.start + own.len ? position + 1 : position - 1;
      }
      const idAt = (p: number | undefined) => (p === undefined ? null : entries[p].id);
      const photo = {
        entry: { ...entries[position], ...m.viewerEntry },
        previous: idAt(previous),
        next: idAt(next),
        series: own ? entries.slice(own.start, own.start + own.len) : [],
        afterReject: idAt(after),
        seriesEdited: (own as { edited?: boolean } | undefined)?.edited ?? false,
        pinned: pinned.includes(position),
        details: { sizeBytes: 7_835_038, resolution: { width: 5472, height: 3648 } },
      };
      return { kind: 'photo', photo };
    }

    const internals = {
      // Windows-style URLs, as Tauri builds them for custom protocols there.
      convertFileSrc(filePath: string, protocol: string) {
        return `http://${protocol}.localhost/${encodeURIComponent(filePath)}`;
      },
      transformCallback(callback: (payload: unknown) => void) {
        const id = nextId++;
        callbacks.set(id, callback);
        return id;
      },
      unregisterCallback(id: number) {
        callbacks.delete(id);
      },
      async invoke(cmd: string, args: Record<string, unknown>) {
        const cached = (
          window as unknown as { __cacheCommand: (cmd: string, args: unknown) => unknown }
        ).__cacheCommand(cmd, args);
        if (cached !== undefined) return cached;
        switch (cmd) {
          case 'plugin:dialog|open':
            return m.pickedFolder;
          case 'start_scan': {
            // Channel messages are delivered as { index, message } to the channel callback.
            const channel = args.onProgress as { id: number };
            const send = callbacks.get(channel.id);
            m.scanProgress.forEach((message, index) => send?.({ index, message }));
            await (m.scanHeld ? scanReleased : new Promise((resolve) => setTimeout(resolve, 300)));
            if ('err' in m.scanResult) {
              throw m.scanResult.err;
            }
            send?.({ index: m.scanProgress.length, end: true });
            const refresh = m.refresh;
            if (refresh) setTimeout(() => emit('scan-refreshed', refresh.summary), refresh.afterMs);
            const { scanId } = m.scanResult.ok;
            m.completing?.steps.forEach((step, i) =>
              setTimeout(
                () => emit('scan-completing', { scanId, ...step }),
                (i + 1) * (m.completing?.everyMs ?? 0),
              ),
            );
            analyse(scanId);
            return m.scanResult.ok;
          }
          case 'get_timeline':
            return timeline();
          case 'get_series': {
            const ranges = series((args.maxGapSeconds as number | undefined) ?? 10) as object[];
            return {
              order: m.order ?? timeline().map((_, i) => i),
              series: ranges.map((range) => ({
                label: { kind: 'plain' },
                edited: false,
                ...range,
              })),
              pinned,
            };
          }
          case 'edit_series': {
            const outcome = m.seriesEdits?.[editsMade];
            if (!outcome) throw { code: 'seriesChanged' };
            editsMade++;
            const edit = args.edit as { kind: string; photo: number };
            history.push({
              kind: 'edit',
              edit: edit.kind,
              photo: edit.photo,
              changed: outcome.changed ?? [edit.photo],
              before: { series: m.series, pinned },
            });
            m.series = outcome.series;
            pinned = outcome.pinned ?? [];
            emit('timeline-changed');
            return { name: nameOf(edit.photo), changed: outcome.changed ?? [edit.photo] };
          }
          case 'get_viewer_photo':
            return viewerPhoto(args.request as { id: number; mode: string; gap: number });
          case 'open_viewer':
            return null;
          case 'current_viewer_request':
            return m.viewerRequest ?? null;
          // Events and window calls have no effect in a plain browser.
          case 'plugin:event|listen': {
            const event = args.event as string;
            listeners.set(event, [...(listeners.get(event) ?? []), args.handler as number]);
            return nextId++;
          }
          case 'reject_photo': {
            const id = args.id as number;
            rejected.push(id);
            history.push({ kind: 'reject', id });
            const toTrash = args.destination === 'trash';
            if (toTrash) trashed.add(id);
            emit('timeline-changed');
            const newFolder = { pl: 'Odrzucone', en: 'Rejected', de: 'Abgelehnt' } as const;
            const folder = m.rejectedFolder ?? newFolder[m.language?.language ?? 'pl'];
            const to = toTrash ? { kind: 'trash' } : { kind: 'folder', folder };
            return { name: nameOf(id), to };
          }
          case 'undo': {
            const index = undoableIndex();
            if (index < 0) return null;
            const [action] = history.splice(index, 1);
            const undone = undoAction(action);
            emit('timeline-changed');
            return undone;
          }
          case 'accept_photo':
          case 'unaccept_photo': {
            const id = args.id as number;
            const accept = cmd === 'accept_photo';
            if (accept !== accepted.has(id)) {
              if (accept) accepted.add(id);
              else accepted.delete(id);
            }
            emit('accepted-changed');
            return { name: nameOf(id) };
          }
          case 'get_focus_marks': {
            const current = 'ok' in m.scanResult && m.scanResult.ok.scanId === args.scanId;
            if (!current) return { sharpest: [], lessSharp: [] };
            return focusMarks((args.maxGapSeconds as number | undefined) ?? 10);
          }
          case 'prioritize_analysis':
            return null;
          case 'get_accepted_ids':
            return [...accepted].filter((id) => !rejected.includes(id));
          case 'check_for_update':
            return { currentVersion: '0.9.0', update: m.update ?? null };
          case 'install_update': {
            const send = callbacks.get((args.onProgress as { id: number }).id);
            (m.installProgress ?? []).forEach((message, index) => send?.({ index, message }));
            return new Promise(() => {});
          }
          case 'open_release_page':
            if (m.openReleasePageError !== undefined) throw m.openReleasePageError;
            return null;
          case 'plugin:app|version':
            return '0.9.0';
          case 'get_undo_state':
            return undoState();
          case 'refresh_folder':
            // Runs until the test sends `scan-refreshed`.
            if ('ok' in m.scanResult) emit('scan-refreshing', m.scanResult.ok.scanId);
            return null;
          case 'check_photo_file':
            return m.vanished ?? null;
          case 'get_language':
            return m.language ?? { language: 'pl', locale: 'pl-PL', choice: 'system' };
          case 'plugin:event|unlisten':
          case 'plugin:event|emit_to':
          case 'plugin:window|set_title':
          case 'plugin:window|close':
            return null;
          default:
            throw new Error(`Unmocked Tauri command: ${cmd}`);
        }
      },
      metadata: {
        currentWindow: { label: new URLSearchParams(location.search).get('window') ?? 'main' },
        currentWebview: { label: 'main', windowLabel: 'main' },
      },
    };

    // Records every command for `invokedCommands`.
    const invoked: { cmd: string; args: unknown }[] = [];
    Object.defineProperty(window, '__invoked', { value: invoked });
    const invoke = internals.invoke;
    internals.invoke = (cmd, args) => {
      invoked.push({ cmd, args });
      return invoke(cmd, args);
    };

    Object.defineProperty(window, '__TAURI_INTERNALS__', { value: internals });
    // Used by the cache mock to answer through channels.
    Object.defineProperty(window, '__tauriCallbacks', { value: callbacks });
    // Used by `emitTauriEvent`.
    Object.defineProperty(window, '__emitTauriEvent', { value: emit });
    Object.defineProperty(window, '__releaseScan', { value: releaseScan });
    // Used by `unlisten` of the event API.
    Object.defineProperty(window, '__TAURI_EVENT_PLUGIN_INTERNALS__', {
      value: { unregisterListener() {} },
    });
  }, mock);
}
