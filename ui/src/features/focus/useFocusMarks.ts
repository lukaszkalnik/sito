import { useEffect, useState } from 'react';

import { useTimelineRevision } from '../reject/useTimelineRevision';
import { getFocusMarks, onFocusMarksChanged, type FocusMarks } from './api';

const NONE: FocusMarks = new Map();

/** Counts the `focus-marks-changed` events of scan `scanId`, so effects that depend on it reload. */
function useMarksRevision(scanId: number): number {
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    const unlisten = onFocusMarksChanged((changed) => {
      if (changed === scanId) setRevision((r) => r + 1);
    });
    return () => void unlisten.then((stop) => stop());
  }, [scanId]);
  return revision;
}

/**
 * The focus marks of scan `scanId` with series at `gap` (seconds), reloaded
 * when the analysis pass measured more photos, and when photos are rejected,
 * restored, refreshed or series edited (which can change the marks).
 */
export function useFocusMarks(scanId: number, gap: number): FocusMarks {
  const timelineRevision = useTimelineRevision();
  const marksRevision = useMarksRevision(scanId);
  // Remembers which scan the marks belong to, so another scan never shows them.
  const [loaded, setLoaded] = useState<{ scanId: number; marks: FocusMarks } | null>(null);
  useEffect(() => {
    let active = true;
    getFocusMarks(scanId, gap).then(
      (marks) => active && setLoaded({ scanId, marks }),
      (err: unknown) => console.error('Cannot load the focus marks', err),
    );
    return () => {
      active = false;
    };
  }, [scanId, gap, timelineRevision, marksRevision]);
  return loaded?.scanId === scanId ? loaded.marks : NONE;
}
