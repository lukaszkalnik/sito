import { act, renderHook, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { onTimelineChanged } from '../reject/api';
import { getFocusMarks, onFocusMarksChanged } from './api';
import { useFocusMarks } from './useFocusMarks';

vi.mock('./api', () => ({
  getFocusMarks: vi.fn(),
  onFocusMarksChanged: vi.fn(),
}));
vi.mock('../reject/api', () => ({
  onTimelineChanged: vi.fn(),
}));

/** Records the handlers `listen` gets, so a test can send the event. */
function captureHandler<T extends unknown[]>(
  listen: (handler: (...args: T) => void) => Promise<() => void>,
) {
  const handlers: ((...args: T) => void)[] = [];
  vi.mocked(listen).mockImplementation((handler) => {
    handlers.push(handler);
    return Promise.resolve(() => {});
  });
  return (...args: T) => handlers.forEach((handler) => handler(...args));
}

const MARKS = new Map([
  [2, 'sharpest'],
  [5, 'lessSharp'],
] as const);

describe('useFocusMarks', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getFocusMarks).mockResolvedValue(MARKS);
  });

  it('loads the marks of the scan at the gap and reloads them when they changed', async () => {
    const marksChanged = captureHandler(onFocusMarksChanged);
    captureHandler(onTimelineChanged);
    const { result } = renderHook(() => useFocusMarks(1, 10));
    await waitFor(() => expect(result.current).toEqual(MARKS));
    expect(getFocusMarks).toHaveBeenLastCalledWith(1, 10);

    vi.mocked(getFocusMarks).mockResolvedValue(new Map([[5, 'sharpest']]));
    act(() => marksChanged(1));

    await waitFor(() => expect(result.current.get(5)).toBe('sharpest'));
  });

  it('ignores changes of another scan', async () => {
    const marksChanged = captureHandler(onFocusMarksChanged);
    captureHandler(onTimelineChanged);
    renderHook(() => useFocusMarks(1, 10));
    await waitFor(() => expect(getFocusMarks).toHaveBeenCalledOnce());

    act(() => marksChanged(2));

    expect(getFocusMarks).toHaveBeenCalledOnce();
  });

  it('reloads them when the timeline changes or another gap is shown', async () => {
    captureHandler(onFocusMarksChanged);
    const timelineChanged = captureHandler(onTimelineChanged);
    const { result, rerender } = renderHook(({ gap }) => useFocusMarks(1, gap), {
      initialProps: { gap: 10 },
    });
    await waitFor(() => expect(result.current.size).toBe(2));

    vi.mocked(getFocusMarks).mockResolvedValue(new Map());
    act(() => timelineChanged());
    await waitFor(() => expect(result.current.size).toBe(0));

    vi.mocked(getFocusMarks).mockResolvedValue(MARKS);
    rerender({ gap: 30 });
    await waitFor(() => expect(result.current.size).toBe(2));
    expect(getFocusMarks).toHaveBeenLastCalledWith(1, 30);
  });

  it('never shows the marks of another scan', async () => {
    captureHandler(onFocusMarksChanged);
    captureHandler(onTimelineChanged);
    const { result, rerender } = renderHook(({ scanId }) => useFocusMarks(scanId, 10), {
      initialProps: { scanId: 1 },
    });
    await waitFor(() => expect(result.current.size).toBe(2));

    vi.mocked(getFocusMarks).mockReturnValue(new Promise(() => {}));
    rerender({ scanId: 2 });

    expect(result.current.size).toBe(0);
  });
});
