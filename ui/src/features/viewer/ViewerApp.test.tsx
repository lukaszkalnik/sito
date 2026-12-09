import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { onTimelineChanged, rejectPhoto, undo, undoState } from '../reject/api';
import { prioritizeAnalysis } from '../focus/api';
import { refreshFolder } from '../scan/api';
import type { TimelineEntry } from '../timeline/api';
import { getTimeline } from '../timeline/api';
import {
  closeWindow,
  currentViewerRequest,
  getViewerPhoto,
  onViewerContext,
  onViewerShow,
  sendViewerShown,
  setWindowTitle,
  type ViewerAnswer,
  type ViewerPhoto,
} from './api';
import { ViewerApp } from './ViewerApp';

vi.mock('../timeline/api', async (importActual) => ({
  ...(await importActual<typeof import('../timeline/api')>()),
  getTimeline: vi.fn(),
}));
vi.mock('../reject/api', async (importActual) => ({
  ...(await importActual<typeof import('../reject/api')>()),
  undoState: vi.fn(),
  undo: vi.fn(),
  onTimelineChanged: vi.fn(),
  rejectPhoto: vi.fn(),
}));
vi.mock('../timeline/thumbnails', () => ({
  thumbnailUrl: (scanId: number, id: number) => `thumb://localhost/${id}?scan=${scanId}`,
}));
vi.mock('../scan/api', () => ({ refreshFolder: vi.fn(() => Promise.resolve()) }));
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
vi.mock('./api', async (importActual) => ({
  ...(await importActual<typeof import('./api')>()),
  closeWindow: vi.fn(),
  currentViewerRequest: vi.fn(),
  getViewerPhoto: vi.fn(),
  onViewerShow: vi.fn(),
  onViewerContext: vi.fn(),
  sendViewerShown: vi.fn(),
  photoUrl: (scanId: number, id: number) => `photo://localhost/${id}?scan=${scanId}`,
  setWindowTitle: vi.fn(() => Promise.resolve()),
}));

function entry(id: number): TimelineEntry {
  return {
    id,
    name: `IMG_${id}.jpg`,
    relativeDir: '',
    relativePath: `IMG_${id}.jpg`,
    takenAt: '2024-06-01T12:00:00',
    timeSource: 'exif',
    format: 'jpeg',
  };
}

/** The answer with photo `id`, going on to `afterReject` after a rejection. */
function page(id: number, afterReject: number | null): ViewerAnswer {
  const photo: ViewerPhoto = {
    entry: entry(id),
    previous: null,
    next: null,
    series: [],
    afterReject,
    seriesEdited: false,
    pinned: false,
    details: { sizeBytes: 812 * 1024, resolution: null },
  };
  return { kind: 'photo', photo };
}

const spinner = () => screen.queryByRole('status', { name: 'Wczytywanie zdjęcia…' });

describe('ViewerApp', () => {
  beforeEach(() => {
    localStorage.clear();
    vi.resetAllMocks();
    const noUnlisten = () => Promise.resolve(() => {});
    vi.mocked(onViewerShow).mockImplementation(noUnlisten);
    vi.mocked(onViewerContext).mockImplementation(noUnlisten);
    vi.mocked(onTimelineChanged).mockImplementation(noUnlisten);
    vi.mocked(undoState).mockResolvedValue('none');
    vi.mocked(currentViewerRequest).mockResolvedValue({ id: 3, scanId: 1, mode: 'all', gap: 10 });
    vi.mocked(sendViewerShown).mockResolvedValue();
    vi.mocked(setWindowTitle).mockResolvedValue();
  });

  it('tells the main window which photo it shows, also after a rejection', async () => {
    vi.mocked(getViewerPhoto).mockImplementation((request) =>
      Promise.resolve(page(request.id, request.id === 3 ? 4 : null)),
    );
    vi.mocked(rejectPhoto).mockResolvedValue({
      name: 'IMG_3.jpg',
      to: { kind: 'folder', folder: 'Odrzucone' },
    });
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    // The announcement is an effect, which may run only after the photo is on screen.
    await vi.waitFor(() => expect(sendViewerShown).toHaveBeenLastCalledWith({ scanId: 1, id: 3 }));
    await userEvent.click(screen.getByRole('button', { name: 'Odrzuć' }));
    await screen.findByText('IMG_4.jpg', { selector: '.viewer-name' });

    await vi.waitFor(() => expect(sendViewerShown).toHaveBeenLastCalledWith({ scanId: 1, id: 4 }));
  });

  it('moves on like after a rejection when a refresh found the photo gone', async () => {
    const handlers: (() => void)[] = [];
    vi.mocked(onTimelineChanged).mockImplementation((handler) => {
      handlers.push(handler);
      return Promise.resolve(() => {});
    });
    let gone = false;
    vi.mocked(getViewerPhoto).mockImplementation((request) =>
      Promise.resolve(request.id === 3 && gone ? { kind: 'missing' } : page(request.id, 4)),
    );
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    gone = true;
    act(() => handlers.forEach((handler) => handler()));

    expect(await screen.findByText('IMG_4.jpg', { selector: '.viewer-name' })).toBeInTheDocument();
  });

  it('keeps its photo after an undone edit and pulses the changed photos of its strip', async () => {
    vi.mocked(undoState).mockResolvedValue('available');
    vi.mocked(undo).mockResolvedValue({
      kind: 'edit',
      edit: 'remove',
      name: 'IMG_5.jpg',
      changed: [5],
    });
    vi.mocked(getViewerPhoto).mockImplementation((request) => {
      const answer = page(request.id, null);
      if (answer.kind !== 'photo') return Promise.resolve(answer);
      return Promise.resolve({
        kind: 'photo',
        photo: { ...answer.photo, series: [entry(3), entry(5)] },
      });
    });
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });
    const strip = screen.getByRole('navigation', { name: 'Zdjęcia w serii' });
    await vi.waitFor(() =>
      expect(screen.getByRole('button', { name: 'Cofnij' })).not.toBeDisabled(),
    );

    await userEvent.click(screen.getByRole('button', { name: 'Cofnij' }));

    expect(undo).toHaveBeenCalledWith(10);
    expect(await screen.findByText('Cofnięto wyjęcie IMG_5.jpg z serii')).toBeInTheDocument();
    expect(screen.getByText('IMG_3.jpg', { selector: '.viewer-name' })).toBeInTheDocument();
    const items = within(strip).getAllByRole('button');
    expect(items.map((item) => item.classList.contains('viewer-strip-item--pulsed'))).toEqual([
      false,
      true,
    ]);
  });

  it('refreshes the folder with F5', async () => {
    vi.mocked(getViewerPhoto).mockResolvedValue(page(3, null));
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    await userEvent.keyboard('{F5}');

    expect(refreshFolder).toHaveBeenCalledOnce();
  });

  it('shows a spinner while it waits for its photo', () => {
    vi.mocked(currentViewerRequest).mockReturnValue(new Promise(() => {}));

    render(<ViewerApp />);

    expect(spinner()).toBeInTheDocument();
  });

  it('shows a spinner while the photo is looked up', async () => {
    vi.mocked(getViewerPhoto).mockReturnValue(new Promise(() => {}));

    render(<ViewerApp />);

    await vi.waitFor(() => expect(getViewerPhoto).toHaveBeenCalled());
    expect(spinner()).toBeInTheDocument();
  });

  it('says so when the folder of its scan is no longer open', async () => {
    vi.mocked(getViewerPhoto).mockResolvedValue({ kind: 'scanReplaced' });

    render(<ViewerApp />);

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Ten folder nie jest już otwarty w oknie głównym. Wybierz zdjęcie w oknie głównym.',
    );
    expect(spinner()).not.toBeInTheDocument();
  });

  describe('window title', () => {
    /** Shows photo 3, then answers `next` once the timeline changed. */
    async function showThenAnswer(next: () => Promise<ViewerAnswer>) {
      const handlers: (() => void)[] = [];
      vi.mocked(onTimelineChanged).mockImplementation((handler) => {
        handlers.push(handler);
        return Promise.resolve(() => {});
      });
      vi.mocked(getViewerPhoto).mockResolvedValueOnce(page(3, null)).mockImplementation(next);
      render(<ViewerApp />);
      await vi.waitFor(() => expect(setWindowTitle).toHaveBeenLastCalledWith('IMG_3.jpg – Sito'));
      act(() => handlers.forEach((handler) => handler()));
    }

    it('is „Sito” once the folder is no longer open', async () => {
      await showThenAnswer(() => Promise.resolve({ kind: 'scanReplaced' }));

      await screen.findByRole('alert');
      expect(setWindowTitle).toHaveBeenLastCalledWith('Sito');
    });

    it('is „Sito” when the photo cannot be loaded', async () => {
      await showThenAnswer(() => Promise.reject(new Error('broken')));

      await screen.findByRole('alert');
      expect(setWindowTitle).toHaveBeenLastCalledWith('Sito');
    });

    it('names the photo again once one is shown', async () => {
      let replaced = true;
      await showThenAnswer(() =>
        Promise.resolve(replaced ? { kind: 'scanReplaced' } : page(4, null)),
      );
      await vi.waitFor(() => expect(setWindowTitle).toHaveBeenLastCalledWith('Sito'));

      replaced = false;
      act(() => {
        vi.mocked(onTimelineChanged).mock.calls.forEach(([handler]) => handler());
      });

      await vi.waitFor(() => expect(setWindowTitle).toHaveBeenLastCalledWith('IMG_4.jpg – Sito'));
    });

    it('is „Sito” once the last photo is rejected', async () => {
      vi.mocked(getViewerPhoto).mockResolvedValue(page(3, null));
      vi.mocked(rejectPhoto).mockResolvedValue({
        name: 'IMG_3.jpg',
        to: { kind: 'folder', folder: 'Odrzucone' },
      });
      render(<ViewerApp />);
      await vi.waitFor(() => expect(setWindowTitle).toHaveBeenLastCalledWith('IMG_3.jpg – Sito'));

      await userEvent.click(screen.getByRole('button', { name: 'Odrzuć' }));

      await screen.findByText('Brak zdjęć do pokazania.');
      expect(setWindowTitle).toHaveBeenLastCalledWith('Sito');
    });

    it('keeps the photo’s name while the next photo loads', async () => {
      vi.mocked(getViewerPhoto)
        .mockResolvedValueOnce(page(3, 4))
        .mockReturnValue(new Promise(() => {}));
      vi.mocked(rejectPhoto).mockResolvedValue({
        name: 'IMG_3.jpg',
        to: { kind: 'folder', folder: 'Odrzucone' },
      });
      render(<ViewerApp />);
      await vi.waitFor(() => expect(setWindowTitle).toHaveBeenLastCalledWith('IMG_3.jpg – Sito'));

      await userEvent.click(screen.getByRole('button', { name: 'Odrzuć' }));

      await vi.waitFor(() => expect(getViewerPhoto).toHaveBeenCalledTimes(2));
      expect(setWindowTitle).toHaveBeenCalledTimes(1);
    });
  });

  it('asks for the series of the photo it shows to be rated first', async () => {
    vi.mocked(getViewerPhoto).mockImplementation((request) =>
      Promise.resolve(page(request.id, request.id === 3 ? 4 : null)),
    );
    vi.mocked(rejectPhoto).mockResolvedValue({
      name: 'IMG_3.jpg',
      to: { kind: 'folder', folder: 'Odrzucone' },
    });
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });
    await vi.waitFor(() => expect(prioritizeAnalysis).toHaveBeenLastCalledWith(3));

    await userEvent.click(screen.getByRole('button', { name: 'Odrzuć' }));
    await screen.findByText('IMG_4.jpg', { selector: '.viewer-name' });

    await vi.waitFor(() => expect(prioritizeAnalysis).toHaveBeenLastCalledWith(4));
  });

  it('shows its photo without loading the whole timeline', async () => {
    vi.mocked(getViewerPhoto).mockResolvedValue(page(3, null));

    render(<ViewerApp />);

    expect(await screen.findByText('IMG_3.jpg')).toBeInTheDocument();
    expect(getViewerPhoto).toHaveBeenCalledWith({ id: 3, scanId: 1, mode: 'all', gap: 10 });
    expect(getTimeline).not.toHaveBeenCalled();
  });

  it('continues with the photo the backend picked after a rejection', async () => {
    vi.mocked(getViewerPhoto).mockImplementation((request) =>
      Promise.resolve(page(request.id, request.id === 3 ? 4 : null)),
    );
    vi.mocked(rejectPhoto).mockResolvedValue({
      name: 'IMG_3.jpg',
      to: { kind: 'folder', folder: 'Odrzucone' },
    });
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    await userEvent.click(screen.getByRole('button', { name: 'Odrzuć' }));

    expect(rejectPhoto).toHaveBeenCalledWith(3, 'folder');
    expect(await screen.findByText('IMG_4.jpg', { selector: '.viewer-name' })).toBeInTheDocument();
  });

  it('names the folder the photo went to, also another language’s', async () => {
    vi.mocked(getViewerPhoto).mockImplementation((request) =>
      Promise.resolve(page(request.id, request.id === 3 ? 4 : null)),
    );
    vi.mocked(rejectPhoto).mockResolvedValue({
      name: 'IMG_3.jpg',
      to: { kind: 'folder', folder: 'Rejected' },
    });
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    await userEvent.click(screen.getByRole('button', { name: 'Odrzuć' }));

    expect(await screen.findByText('IMG_3.jpg → Rejected')).toBeInTheDocument();
  });

  it('says so once no photo is left', async () => {
    vi.mocked(getViewerPhoto).mockResolvedValue(page(3, null));
    vi.mocked(rejectPhoto).mockResolvedValue({
      name: 'IMG_3.jpg',
      to: { kind: 'folder', folder: 'Odrzucone' },
    });
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    await userEvent.click(screen.getByRole('button', { name: 'Odrzuć' }));

    expect(await screen.findByText('Brak zdjęć do pokazania.')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Odrzuć' })).toBeNull();
  });

  it('rejects into the trash once it is chosen, and says so', async () => {
    localStorage.setItem('sito.rejectDestination', 'trash');
    vi.mocked(getViewerPhoto).mockImplementation((request) =>
      Promise.resolve(page(request.id, request.id === 3 ? 4 : null)),
    );
    vi.mocked(rejectPhoto).mockResolvedValue({ name: 'IMG_3.jpg', to: { kind: 'trash' } });
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    const button = screen.getByRole('button', { name: 'Odrzuć' });
    expect(button).toHaveAttribute('title', 'Przenieś zdjęcie do kosza (Delete)');
    await userEvent.click(button);

    expect(rejectPhoto).toHaveBeenCalledWith(3, 'trash');
    expect(await screen.findByText('IMG_3.jpg → Kosz')).toBeInTheDocument();
  });

  it('explains a drive without a trash', async () => {
    localStorage.setItem('sito.rejectDestination', 'trash');
    vi.mocked(getViewerPhoto).mockResolvedValue(page(3, null));
    vi.mocked(rejectPhoto).mockRejectedValue({ code: 'noTrash' });
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    await userEvent.click(screen.getByRole('button', { name: 'Odrzuć' }));

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Ten dysk nie ma kosza – wybierz folder „Odrzucone”.',
    );
  });

  it('explains an „Odrzucone” folder that is a link', async () => {
    vi.mocked(getViewerPhoto).mockResolvedValue(page(3, null));
    vi.mocked(rejectPhoto).mockRejectedValue({ code: 'rejectedDirIsLink' });
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    await userEvent.click(screen.getByRole('button', { name: 'Odrzuć' }));

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Folder „Odrzucone” jest skrótem do innego miejsca. Usuń skrót, aby odrzucać zdjęcia do folderu.',
    );
  });

  it('closes once on a double-click of „Zamknij”', async () => {
    vi.mocked(getViewerPhoto).mockResolvedValue(page(3, null));
    // Still closing when the second click arrives.
    vi.mocked(closeWindow).mockReturnValue(new Promise(() => {}));
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    await userEvent.dblClick(screen.getByRole('button', { name: 'Zamknij' }));

    expect(closeWindow).toHaveBeenCalledOnce();
  });

  it('rejects only one photo on a double-click of „Odrzuć”', async () => {
    vi.mocked(getViewerPhoto).mockImplementation((request) =>
      Promise.resolve(page(request.id, request.id + 1)),
    );
    vi.mocked(rejectPhoto).mockImplementation((id) =>
      Promise.resolve({ name: `IMG_${id}.jpg`, to: { kind: 'trash' } }),
    );
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });

    await userEvent.dblClick(screen.getByRole('button', { name: 'Odrzuć' }));
    await screen.findByText('IMG_4.jpg', { selector: '.viewer-name' });

    expect(rejectPhoto).toHaveBeenCalledOnce();
  });

  it('shows on „Odrzuć” where the photo goes, following the main window', async () => {
    vi.mocked(getViewerPhoto).mockResolvedValue(page(3, null));
    render(<ViewerApp />);
    await screen.findByText('IMG_3.jpg', { selector: '.viewer-name' });
    const button = screen.getByRole('button', { name: 'Odrzuć' });
    // The icon is decoration: the button's name stays „Odrzuć”.
    const icon = () => button.querySelector('svg[aria-hidden="true"]');

    expect(icon()).toHaveAttribute('data-icon', 'folder');
    expect(button).toHaveAttribute('title', 'Przenieś zdjęcie do podfolderu „Odrzucone” (Delete)');

    // The main window switches to the trash.
    act(() => {
      localStorage.setItem('sito.rejectDestination', 'trash');
      window.dispatchEvent(
        new StorageEvent('storage', { key: 'sito.rejectDestination', newValue: 'trash' }),
      );
    });

    expect(icon()).toHaveAttribute('data-icon', 'trash');
    expect(button).toHaveAttribute('title', 'Przenieś zdjęcie do kosza (Delete)');
  });
});
