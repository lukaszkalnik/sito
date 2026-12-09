import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

/** A photo's focus mark within its series. */
export type FocusMark = 'sharpest' | 'lessSharp';

/** The focus marks of a scan, by photo id; unmarked photos are not in it. */
export type FocusMarks = ReadonlyMap<number, FocusMark>;

/** How far the analysis pass of a scan is. Mirrors `AnalysisProgressDto`. */
export interface AnalysisProgress {
  scanId: number;
  /** Series photos measured, including those measured before. */
  done: number;
  /** Series photos at the gap in use. */
  total: number;
}

const FOCUS_MARKS_CHANGED = 'focus-marks-changed';
const ANALYSIS_PROGRESS = 'analysis-progress';

function isIdList(value: unknown): value is readonly number[] {
  return Array.isArray(value) && value.every((id) => typeof id === 'number');
}

/** Checks the answer of `get_focus_marks` (`{ sharpest, lessSharp }`) and maps it by id. */
export function parseFocusMarks(value: unknown): FocusMarks {
  if (typeof value !== 'object' || value === null) {
    throw new Error('get_focus_marks returned no marks');
  }
  const { sharpest, lessSharp } = value as Record<string, unknown>;
  if (!isIdList(sharpest) || !isIdList(lessSharp)) {
    throw new Error('get_focus_marks returned no lists of ids');
  }
  return new Map<number, FocusMark>([
    ...sharpest.map((id) => [id, 'sharpest'] as const),
    ...lessSharp.map((id) => [id, 'lessSharp'] as const),
  ]);
}

/**
 * The focus marks of scan `scanId` with series at most `maxGapSeconds`
 * apart; none once another scan is shown.
 */
export async function getFocusMarks(scanId: number, maxGapSeconds: number): Promise<FocusMarks> {
  return parseFocusMarks(await invoke<unknown>('get_focus_marks', { scanId, maxGapSeconds }));
}

/** Measures the series of photo `id` next, as the viewer shows it. */
export async function prioritizeAnalysis(id: number): Promise<void> {
  return invoke('prioritize_analysis', { id });
}

/** Calls `handler` with the scan id whenever its focus marks may have changed. */
export async function onFocusMarksChanged(handler: (scanId: number) => void): Promise<UnlistenFn> {
  return listen<number>(FOCUS_MARKS_CHANGED, (event) => handler(event.payload));
}

/** Calls `handler` with the analysis pass's progress, about once a second. */
export async function onAnalysisProgress(
  handler: (progress: AnalysisProgress) => void,
): Promise<UnlistenFn> {
  return listen<AnalysisProgress>(ANALYSIS_PROGRESS, (event) => handler(event.payload));
}
