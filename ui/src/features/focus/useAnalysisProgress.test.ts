import { act, renderHook } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import { onAnalysisProgress, type AnalysisProgress } from './api';
import { useAnalysisProgress } from './useAnalysisProgress';

vi.mock('./api', () => ({
  onAnalysisProgress: vi.fn(),
}));

function renderProgress(scanId: number) {
  let send: (progress: AnalysisProgress) => void = () => {};
  vi.mocked(onAnalysisProgress).mockImplementation((handler) => {
    send = handler;
    return Promise.resolve(() => {});
  });
  const { result } = renderHook(() => useAnalysisProgress(scanId));
  return { result, send: (progress: AnalysisProgress) => act(() => send(progress)) };
}

describe('useAnalysisProgress', () => {
  it('is null until the pass reports', () => {
    const { result } = renderProgress(1);
    expect(result.current).toBeNull();
  });

  it('gives the progress while photos are left and null once done', () => {
    const { result, send } = renderProgress(1);

    send({ scanId: 1, done: 3, total: 10 });
    expect(result.current).toEqual({ done: 3, total: 10 });

    send({ scanId: 1, done: 10, total: 10 });
    expect(result.current).toBeNull();
  });

  it('ignores the progress of another scan', () => {
    const { result, send } = renderProgress(1);

    send({ scanId: 2, done: 3, total: 10 });

    expect(result.current).toBeNull();
  });
});
