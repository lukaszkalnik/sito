import { expect, test, type Page } from '@playwright/test';

import { BASE, photo, servePixels } from './gallery';
import { mockTauri, type TauriMock } from './tauri-mock';
import { showView } from './timeline-helpers';

// In the first series of BASE (ids 0–2: IMG_00030 to IMG_00028), IMG_00030
// is the sharpest, IMG_00029 within neither threshold of it and IMG_00028
// clearly less sharp; without IMG_00030, IMG_00028 is clearly less sharp
// than IMG_00029.
const WIDTHS = { 0: 100, 1: 120, 2: 200 };

const tile = (page: Page, name: string) =>
  page.getByTestId('timeline-tile').filter({ hasText: name });
const sharpest = (page: Page, name: string) =>
  tile(page, name).getByRole('img', { name: 'Najostrzejsze' });
const lessSharp = (page: Page, name: string) =>
  tile(page, name).getByRole('img', { name: 'Mniej ostre' });
const anyMark = (page: Page) => page.getByRole('img', { name: /^(Najostrzejsze|Mniej ostre)$/ });

async function openGrid(page: Page, mock: Partial<TauriMock>) {
  await servePixels(page);
  await mockTauri(page, { ...BASE, ...mock });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto('/');
  await page.getByRole('button', { name: 'Wybierz folder ze zdjęciami' }).click();
}

test('marks arrive while the grid is shown, with the pill counting', async ({ page }) => {
  await openGrid(page, { focus: { widths: WIDTHS, measuredAfterMs: 3000 } });

  await expect(page.getByText('Ocena ostrości: 0 z 30.')).toBeVisible();
  await expect(anyMark(page)).toHaveCount(0);

  await expect(sharpest(page, 'IMG_00030.jpg')).toBeVisible();
  await expect(lessSharp(page, 'IMG_00028.jpg')).toBeVisible();
  await expect(anyMark(page)).toHaveCount(2);
  await expect(page.getByText(/Ocena ostrości/)).toHaveCount(0);
});

test('rejecting the sharpest photo moves the mark, Cofnij brings it back', async ({ page }) => {
  await servePixels(page);
  await mockTauri(page, {
    ...BASE,
    focus: { widths: WIDTHS },
    viewerRequest: { id: 0, scanId: 5, mode: 'series', gap: 10 },
  });
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.goto('/?window=viewer');
  // The bar's badge is text; the strip's marks are images.
  const badge = page.getByText('Najostrzejsze', { exact: true });
  const strip = page.getByRole('navigation', { name: 'Zdjęcia w serii' });
  await expect(photo(page, 'IMG_00030.jpg')).toBeVisible();
  await expect(badge).toBeVisible();
  await expect(strip.getByRole('button', { name: 'IMG_00029.jpg' })).toBeVisible();
  await expect(strip.getByRole('button', { name: 'IMG_00028.jpg (mniej ostre)' })).toBeVisible();

  await page.keyboard.press('Delete');

  await expect(photo(page, 'IMG_00029.jpg')).toBeVisible();
  await expect(badge).toBeVisible();
  await expect(strip.getByRole('button', { name: 'IMG_00029.jpg (najostrzejsze)' })).toBeVisible();
  await expect(strip.getByRole('button', { name: 'IMG_00028.jpg (mniej ostre)' })).toBeVisible();

  await page.keyboard.press('Control+z');

  await expect(photo(page, 'IMG_00030.jpg')).toBeVisible();
  await expect(badge).toBeVisible();
  await expect(strip.getByRole('button', { name: 'IMG_00030.jpg (najostrzejsze)' })).toBeVisible();
  await expect(strip.getByRole('button', { name: 'IMG_00029.jpg' })).toBeVisible();
});

test('taking a photo out of its series takes its mark off and marks the rest again', async ({
  page,
}) => {
  const all = Array.from({ length: 10 }, (_, i) => ({ start: i * 3, len: 3 }));
  await openGrid(page, {
    focus: { widths: WIDTHS },
    series: all,
    seriesEdits: [
      {
        series: [{ start: 1, len: 2, edited: true }, ...all.slice(1)],
        pinned: [0],
      },
    ],
  });
  await showView(page, 'Wszystkie zdjęcia');
  await expect(sharpest(page, 'IMG_00030.jpg')).toBeVisible();

  await tile(page, 'IMG_00030.jpg').click({ button: 'right' });
  await page
    .getByRole('menu', { name: 'Edycja serii' })
    .getByRole('menuitem', { name: 'Wyjmij z serii' })
    .click();

  await expect(sharpest(page, 'IMG_00029.jpg')).toBeVisible();
  await expect(lessSharp(page, 'IMG_00028.jpg')).toBeVisible();
  await expect(tile(page, 'IMG_00030.jpg').getByRole('img', { name: /ostre/i })).toHaveCount(0);
  await expect(anyMark(page)).toHaveCount(2);
});

test('a larger gap marks its new series', async ({ page }) => {
  // IMG_00006 is id 0: pairs 2 s apart, 30 s between pairs. Ids 1 and 2
  // are measured but lie in different series at 10 s.
  await openGrid(page, {
    scanResult: { ok: { scanId: 5, photosFound: 6, unreadableEntries: 0, withoutDate: 0 } },
    timeline: { count: 6, newest: '2024-06-01T12:00:00', stepSeconds: 0, stepPattern: [2, 30] },
    focus: { widths: { 1: 100, 2: 200 } },
  });
  const gap = page.getByRole('spinbutton', { name: 'Odstęp w serii' });
  await expect(page.getByRole('heading', { level: 3 })).toHaveCount(3);
  await expect(anyMark(page)).toHaveCount(0);

  await gap.fill('30');

  await expect(page.getByRole('heading', { level: 3 })).toHaveCount(1);
  await expect(sharpest(page, 'IMG_00005.jpg')).toBeVisible();
  await expect(lessSharp(page, 'IMG_00004.jpg')).toBeVisible();

  await gap.fill('10');

  await expect(page.getByRole('heading', { level: 3 })).toHaveCount(3);
  await expect(anyMark(page)).toHaveCount(0);
});
