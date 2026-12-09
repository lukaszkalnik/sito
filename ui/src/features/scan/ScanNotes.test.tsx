import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import i18n from '../../i18n';
import { ScanNotes } from './ScanNotes';

const noMissing = { photosMissing: false, onRefresh: () => {} };

describe('ScanNotes', () => {
  it('shows nothing without background work', () => {
    render(<ScanNotes {...noMissing} refreshing={false} completing={null} />);

    expect(screen.queryByText(/Sprawdzanie zmian|Uzupełnianie dat/)).not.toBeInTheDocument();
  });

  it('shows the background refresh', () => {
    render(<ScanNotes {...noMissing} refreshing completing={null} />);

    expect(screen.getByText('Sprawdzanie zmian…')).toBeInTheDocument();
  });

  it('shows how far reading EXIF has got, with Polish number formatting', () => {
    render(
      <ScanNotes {...noMissing} refreshing={false} completing={{ done: 1234, total: 34600 }} />,
    );

    // pl-PL groups digits with a space from five digits on.
    expect(screen.getByText(/^Uzupełnianie dat z EXIF: 1234 z 34\s600\.$/)).toBeInTheDocument();
  });

  it('shows both notes together', () => {
    render(<ScanNotes {...noMissing} refreshing completing={{ done: 5, total: 10 }} />);

    expect(
      screen.getByText('Sprawdzanie zmian… Uzupełnianie dat z EXIF: 5 z 10.'),
    ).toBeInTheDocument();
  });

  it.each([
    ['pl', /^Ocena ostrości: 1234 z 8000\.$/],
    ['en', /^Rating sharpness: 1,234 of 8,000\.$/],
    ['de', /^Schärfe wird bewertet: 1\.234 von 8\.000\.$/],
  ])('shows how far rating sharpness has got in %s', async (language, text) => {
    await i18n.changeLanguage(language);
    try {
      render(
        <ScanNotes
          {...noMissing}
          refreshing={false}
          completing={null}
          analysing={{ done: 1234, total: 8000 }}
        />,
      );

      expect(screen.getByText(text)).toBeInTheDocument();
    } finally {
      await i18n.changeLanguage('pl');
    }
  });

  it('notes missing photos with a button to refresh', async () => {
    const onRefresh = vi.fn();
    render(<ScanNotes refreshing={false} completing={null} photosMissing onRefresh={onRefresh} />);

    expect(
      screen.getByText(
        'Niektórych zdjęć nie ma już w otwartym folderze – zostały przeniesione, zmieniły nazwę lub usunięto je.',
      ),
    ).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Odśwież' }));
    expect(onRefresh).toHaveBeenCalledOnce();
  });
});
