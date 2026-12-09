import { describe, expect, it, vi } from 'vitest';

import { parseFocusMarks } from './api';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

describe('parseFocusMarks', () => {
  it('maps the marks by photo id', () => {
    const marks = parseFocusMarks({ sharpest: [1, 4], lessSharp: [2] });

    expect(marks).toEqual(
      new Map([
        [1, 'sharpest'],
        [4, 'sharpest'],
        [2, 'lessSharp'],
      ]),
    );
  });

  it('gives no marks for empty lists', () => {
    expect(parseFocusMarks({ sharpest: [], lessSharp: [] }).size).toBe(0);
  });

  it.each([null, 'x', {}, { sharpest: [1] }, { sharpest: ['1'], lessSharp: [] }])(
    'refuses %j',
    (value) => {
      expect(() => parseFocusMarks(value)).toThrow();
    },
  );
});
