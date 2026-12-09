import { fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { getSeries, getTimeline, type Grouping, type Series, type TimelineEntry } from './api';
import '../../i18n';
import type { Completing, Missing } from '../scan/scanReducer';
import { sendViewerContext } from '../viewer/api';
import { loadFolderView, saveFolderMode } from './folderView';
import { loadGap, saveGap } from './gapSetting';
import { TimelineView } from './TimelineView';

vi.mock('./api', async (importActual) => ({
  ...(await importActual<typeof import('./api')>()),
  getTimeline: vi.fn(),
  getSeries: vi.fn(),
}));
vi.mock('../reject/api', async (importActual) => ({
  ...(await importActual<typeof import('../reject/api')>()),
  undoState: vi.fn(() => Promise.resolve('none')),
  undo: vi.fn(),
  onTimelineChanged: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock('../focus/api', () => ({
  getFocusMarks: vi.fn(() => Promise.resolve(new Map())),
  onFocusMarksChanged: vi.fn(() => Promise.resolve(() => {})),
  onAnalysisProgress: vi.fn(() => Promise.resolve(() => {})),
  prioritizeAnalysis: vi.fn(() => Promise.resolve()),
}));
vi.mock('../accept/api', () => ({
  getAcceptedIds: vi.fn(() => Promise.resolve([])),
  onAcceptedChanged: vi.fn(() => Promise.resolve(() => {})),
  acceptPhoto: vi.fn(),
  unacceptPhoto: vi.fn(),
}));
vi.mock('../viewer/api', () => ({
  openViewer: vi.fn(() => Promise.resolve()),
  sendViewerContext: vi.fn(() => Promise.resolve()),
  onViewerShown: vi.fn(() => Promise.resolve(() => {})),
  onViewerClosed: vi.fn(() => Promise.resolve(() => {})),
}));

const mockedTimeline = vi.mocked(getTimeline);
const mockedSeries = vi.mocked(getSeries);

function entries(count: number): TimelineEntry[] {
  return Array.from({ length: count }, (_, id) => ({
    id,
    name: `IMG_${id}.jpg`,
    relativeDir: '',
    relativePath: `IMG_${id}.jpg`,
    takenAt: '2024-06-01T12:00:00',
    timeSource: 'exif',
    format: 'jpeg',
  }));
}

/**
 * Waits until the status line holds `text`. The line shows the photo count
 * before the series arrive, so finding it is not enough.
 */
async function expectStatus(text: string) {
  const status = await screen.findByRole('status');
  await vi.waitFor(() => expect(status).toHaveTextContent(text));
}

/** `count` series of two photos each. */
function pairs(count: number): Series[] {
  return Array.from({ length: count }, (_, i) => ({
    start: 2 * i,
    len: 2,
    label: { kind: 'plain' },
    edited: false,
  }));
}

/** `series` of a timeline of `count` photos shown in timeline order. */
function grouping(series: Series[], count: number): Grouping {
  return { order: Array.from({ length: count }, (_, i) => i), series, pinned: [] };
}

/** The „Widok” dropdown. */
function viewPicker() {
  return screen.getByRole('combobox', { name: 'Widok' });
}

async function showAll() {
  await userEvent.selectOptions(viewPicker(), 'Wszystkie zdjęcia');
}

function renderView(
  photos: number,
  completing: Completing | null = null,
  {
    busy = false,
    refreshing = false,
    missing = 'none',
    onChooseAnother = () => {},
    onRefresh = () => {},
  }: {
    busy?: boolean;
    refreshing?: boolean;
    missing?: Missing;
    onChooseAnother?: () => void;
    onRefresh?: () => void;
  } = {},
) {
  return render(
    <TimelineView
      path="C:\Zdjęcia"
      summary={{
        scanId: 1,
        photosFound: photos,
        unreadableEntries: 0,
        withoutDate: 0,
        refreshing,
      }}
      completing={completing}
      missing={missing}
      busy={busy}
      onChooseAnother={onChooseAnother}
      onRefresh={onRefresh}
    />,
  );
}

describe('TimelineView', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    localStorage.clear();
  });

  it('shows how far reading EXIF in the background has got', async () => {
    mockedTimeline.mockResolvedValue(entries(2));
    mockedSeries.mockResolvedValue(grouping([], 2));
    renderView(2, { done: 1234, total: 34600 });

    // pl-PL groups digits with a space from five digits on.
    expect(await screen.findByText(/Uzupełnianie dat z EXIF: 1234 z 34\s600\./)).toBeVisible();
    // The note floats over the grid, so the bar's summary line keeps its length.
    expect(screen.getByRole('status')).not.toHaveTextContent('Uzupełnianie dat');
  });

  it('shows the counts and gives the full summary as tooltip', async () => {
    mockedTimeline.mockResolvedValue(entries(2));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 2));
    renderView(2);

    const status = await screen.findByRole('status');
    const full = 'Znaleziono 2 zdjęcia. 1 seria (2 zdjęcia).';
    await vi.waitFor(() => expect(status).toHaveAttribute('title', full));
    expect(screen.getByText('2 zdjęcia · 1 seria')).toBeVisible();
    // Screen readers get the full sentence.
    expect(screen.getByText(full)).toHaveClass('visually-hidden');
  });

  it('shows the folder path whole as tooltip, its last folder as its own part', () => {
    mockedTimeline.mockResolvedValue(entries(2));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 2));
    renderView(2);

    expect(screen.getByTitle('C:\\Zdjęcia')).toHaveTextContent('C:\\Zdjęcia');
    expect(screen.getByText('Zdjęcia')).toBeInTheDocument();
  });

  it('regroups with the gap typed in and remembers it for the folder', async () => {
    saveGap('C:\\Zdjęcia', 4);
    mockedTimeline.mockResolvedValue(entries(6));
    mockedSeries.mockImplementation((gap) =>
      Promise.resolve(grouping(pairs(gap === 30 ? 3 : 1), 6)),
    );
    renderView(6);

    const input = screen.getByRole('spinbutton', { name: 'Odstęp w serii' });
    expect(input).toHaveValue(4);
    await expectStatus('1 seria (2 zdjęcia).');
    expect(mockedSeries).toHaveBeenLastCalledWith(4);

    fireEvent.change(input, { target: { value: '30' } });

    expect(await screen.findByText(/3 serie \(6 zdjęć\)\./)).toBeInTheDocument();
    expect(mockedSeries).toHaveBeenLastCalledWith(30);
    expect(loadGap('C:\\Zdjęcia')).toBe(30);
  });

  it('steps the gap by one second with the buttons, within the range', async () => {
    saveGap('C:\\Zdjęcia', 2);
    mockedTimeline.mockResolvedValue(entries(2));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 2));
    renderView(2);
    const input = screen.getByRole('spinbutton', { name: 'Odstęp w serii' });
    const decrease = screen.getByRole('button', { name: 'Zmniejsz odstęp' });
    const increase = screen.getByRole('button', { name: 'Zwiększ odstęp' });

    await userEvent.click(decrease);
    expect(input).toHaveValue(1);
    expect(decrease).toBeDisabled();
    expect(loadGap('C:\\Zdjęcia')).toBe(1);

    await userEvent.click(increase);
    await userEvent.click(increase);
    expect(input).toHaveValue(3);
    expect(decrease).toBeEnabled();
    expect(mockedSeries).toHaveBeenLastCalledWith(3);
  });

  it('cannot go above the largest gap', () => {
    saveGap('C:\\Zdjęcia', 60);
    mockedTimeline.mockResolvedValue(entries(2));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 2));
    renderView(2);

    expect(screen.getByRole('button', { name: 'Zwiększ odstęp' })).toBeDisabled();
  });

  it('keeps an open viewer in step with the view and gap', async () => {
    mockedTimeline.mockResolvedValue(entries(4));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 4));
    renderView(4);
    expect(sendViewerContext).toHaveBeenLastCalledWith({ mode: 'series', gap: 10 });

    await showAll();
    expect(sendViewerContext).toHaveBeenLastCalledWith({ mode: 'all', gap: 10 });

    await userEvent.click(screen.getByRole('button', { name: 'Zmniejsz odstęp' }));
    expect(sendViewerContext).toHaveBeenLastCalledWith({ mode: 'all', gap: 9 });
  });

  it('starts other folders at the default gap', async () => {
    saveGap('D:\\Inne', 4);
    mockedTimeline.mockResolvedValue(entries(2));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 2));
    renderView(2);

    expect(screen.getByRole('spinbutton', { name: 'Odstęp w serii' })).toHaveValue(10);
    await vi.waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('1 seria'));
    expect(mockedSeries).toHaveBeenCalledWith(10);
  });

  it.each([
    [1, '1 seria (2 zdjęcia).'],
    [2, '2 serie (4 zdjęcia).'],
    [5, '5 serii (10 zdjęć).'],
    [12, '12 serii (24 zdjęcia).'],
    [22, '22 serie (44 zdjęcia).'],
  ])('counts %i series in Polish', async (count, text) => {
    mockedTimeline.mockResolvedValue(entries(2 * count));
    mockedSeries.mockResolvedValue(grouping(pairs(count), 2 * count));
    renderView(2 * count);

    await expectStatus(text);
  });

  it('starts with the series view and switches to all photos', async () => {
    mockedTimeline.mockResolvedValue(entries(4));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 4));
    renderView(4);
    expect(viewPicker()).toHaveValue('series');
    expect(screen.getByRole('option', { name: 'Serie' })).toHaveProperty('selected', true);

    await showAll();

    expect(viewPicker()).toHaveValue('all');
    expect(await screen.findByTestId('timeline')).toBeInTheDocument();
  });

  it('explains when there are no series and still offers all photos', async () => {
    mockedTimeline.mockResolvedValue(entries(3));
    mockedSeries.mockResolvedValue(grouping([], 3));
    renderView(3);

    expect(await screen.findByText('Nie znaleziono serii zdjęć.')).toBeInTheDocument();
    expect(screen.queryByTestId('timeline')).toBeNull();

    await showAll();

    expect(await screen.findByTestId('timeline')).toBeInTheDocument();
    expect(screen.queryByText('Nie znaleziono serii zdjęć.')).toBeNull();
  });

  it('reopens a folder in the view it was left in', async () => {
    saveFolderMode('D:\\Inne', 'series');
    mockedTimeline.mockResolvedValue(entries(4));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 4));
    const first = renderView(4);
    await showAll();
    first.unmount();

    renderView(4);

    expect(viewPicker()).toHaveValue('all');
    expect(loadFolderView('D:\\Inne').mode).toBe('series');
  });

  it('chooses another folder with the folder button, disabled while busy', async () => {
    mockedTimeline.mockResolvedValue(entries(2));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 2));
    const onChooseAnother = vi.fn();
    const view = renderView(2, null, { onChooseAnother });

    await userEvent.click(screen.getByRole('button', { name: 'Wybierz inny folder' }));
    expect(onChooseAnother).toHaveBeenCalledOnce();

    view.unmount();
    renderView(2, null, { busy: true });
    expect(screen.getByRole('button', { name: 'Wybierz inny folder' })).toBeDisabled();
  });

  it('refreshes with „Odśwież” and F5', async () => {
    mockedTimeline.mockResolvedValue(entries(2));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 2));
    const onRefresh = vi.fn();
    const view = renderView(2, null, { onRefresh });

    const button = screen.getByRole('button', { name: 'Odśwież' });
    expect(button).toHaveAttribute('title', 'Sprawdź zmiany w folderze (F5)');
    await userEvent.click(button);
    await userEvent.keyboard('{F5}');
    expect(onRefresh).toHaveBeenCalledTimes(2);
    view.unmount();
  });

  it.each([{ busy: true }, { refreshing: true }])(
    'keeps F5 but does not refresh while %o',
    (options) => {
      mockedTimeline.mockResolvedValue(entries(2));
      mockedSeries.mockResolvedValue(grouping(pairs(1), 2));
      const onRefresh = vi.fn();
      renderView(2, null, { ...options, onRefresh });

      expect(screen.getByRole('button', { name: 'Odśwież' })).toBeDisabled();
      // F5 is still taken, so the page is not reloaded.
      expect(fireEvent.keyDown(window, { key: 'F5' })).toBe(false);
      expect(onRefresh).not.toHaveBeenCalled();
    },
  );

  it('offers a refresh when photos are gone from disk', async () => {
    mockedTimeline.mockResolvedValue(entries(2));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 2));
    const onRefresh = vi.fn();
    renderView(2, null, { missing: 'photos', onRefresh });

    expect(
      screen.getByText(/^Niektórych zdjęć nie ma już w otwartym folderze/),
    ).toBeInTheDocument();
    const buttons = screen.getAllByRole('button', { name: 'Odśwież' });
    expect(buttons).toHaveLength(2);
    await userEvent.click(buttons[1] as HTMLElement);
    expect(onRefresh).toHaveBeenCalledOnce();
  });

  it('says when the folder is gone and offers another one', async () => {
    mockedTimeline.mockResolvedValue(entries(2));
    mockedSeries.mockResolvedValue(grouping(pairs(1), 2));
    const onChooseAnother = vi.fn();
    renderView(2, null, { missing: 'folder', onChooseAnother });

    const notice = screen.getByRole('alert');
    expect(notice).toHaveTextContent(/^Otwartego folderu nie ma już na dysku/);
    await userEvent.click(within(notice).getByRole('button', { name: 'Wybierz inny folder' }));
    expect(onChooseAnother).toHaveBeenCalledOnce();
    // A reconnected drive can be checked again.
    expect(screen.getByRole('button', { name: 'Odśwież' })).toBeEnabled();
    expect(screen.queryByText(/^Niektórych zdjęć/)).not.toBeInTheDocument();
  });
});
