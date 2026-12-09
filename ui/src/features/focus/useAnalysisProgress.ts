import { useEffect, useState } from 'react';

import { onAnalysisProgress, type AnalysisProgress } from './api';

/** How far the analysis pass is: photos measured of all to measure. */
export type AnalysisCount = Pick<AnalysisProgress, 'done' | 'total'>;

/**
 * The progress of the analysis pass of scan `scanId` while it has photos
 * left to measure; `null` before it starts, once it is done, and for
 * another scan.
 */
export function useAnalysisProgress(scanId: number): AnalysisCount | null {
  const [progress, setProgress] = useState<AnalysisProgress | null>(null);
  useEffect(() => {
    const unlisten = onAnalysisProgress(setProgress);
    return () => void unlisten.then((stop) => stop());
  }, []);
  if (progress === null || progress.scanId !== scanId || progress.done >= progress.total) {
    return null;
  }
  return { done: progress.done, total: progress.total };
}
