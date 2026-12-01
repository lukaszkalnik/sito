import { expect, test, type Page } from '@playwright/test';

import { invokedCommands, mockTauri, type TauriMock } from './tauri-mock';
import { photoY, showView, topPhoto, viewPicker } from './timeline-helpers';

const PHOTOS = 10000;

async function openTimeline(page: Page, series: TauriMock['series']) {
  await mockTauri(page, {
    pickedFolder: 'C:\\Zdjęcia',
    scanProgress: [],
    scanResult: {
      ok: { scanId: 1, photosFound: PHOTOS, unreadableEntries: 0, withoutDate: 0 },
    },
    // One photo every 20 minutes, newest on Saturday 1 June 2024 at noon.
    timeline: { count: PHOTOS, newest: '2024-06-01T12:00:00', stepSeconds: 1200 },
    series,
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto('/');
  await page.getByRole('button', { name: 'Wybierz folder ze zdjęciami' }).click();
}

// A series of 3 photos starting at every 10th photo: 1000 series, 3000 photos.
const EVERY_TENTH = { every: 10, size: 3 };

test('shows only series by default, with their count', async ({ page }) => {
  await openTimeline(page, EVERY_TENTH);

  await expect(page.getByRole('status')).toContainText('1000 serii (3000 zdjęć).');
  await expect(viewPicker(page)).toHaveValue('series');
  await expect(page.getByRole('heading', { level: 3 }).first()).toHaveText(
    '3 zdjęcia · 11:20:00–12:00:00',
  );
  await expect(page.getByText('IMG_10000.jpg')).toBeVisible();
  await expect(page.getByText('IMG_09990.jpg')).toBeVisible();
  // The 4th photo is not part of a series, so it is hidden.
  await expect(page.getByText('IMG_09997.jpg')).toHaveCount(0);
});

test('marks series inside the full timeline', async ({ page }) => {
  await openTimeline(page, EVERY_TENTH);

  await showView(page, 'Wszystkie zdjęcia');

  await expect(page.getByText('IMG_09997.jpg')).toBeVisible();
  await expect(page.getByRole('heading', { level: 3 }).first()).toHaveText(
    '3 zdjęcia · 11:20:00–12:00:00',
  );
  // A short series is a tinted block; single photos are not in one.
  const firstSeriesTile = page.getByTestId('timeline-tile').filter({ hasText: 'IMG_10000.jpg' });
  await expect(firstSeriesTile.locator('xpath=ancestor::section[1]')).toHaveClass(/timeline-block/);
  const singleTile = page.getByTestId('timeline-tile').filter({ hasText: 'IMG_09997.jpg' });
  await expect(singleTile.locator('xpath=ancestor::section')).toHaveCount(0);
});

test('renders only the visible series and reaches the oldest one', async ({ page }) => {
  await openTimeline(page, EVERY_TENTH);
  const timeline = page.getByTestId('timeline');
  await expect(timeline).toBeVisible();

  expect(await page.getByTestId('timeline-tile').count()).toBeLessThan(200);
  await timeline.evaluate((el) => el.scrollTo(0, el.scrollHeight));

  // The last series starts at photo 9990 (IMG_00010) and ends with IMG_00008.
  await expect(page.getByText('IMG_00008.jpg')).toBeVisible();
  expect(await page.getByTestId('timeline-tile').count()).toBeLessThan(200);
});

test('explains when there are no series', async ({ page }) => {
  await openTimeline(page, []);

  await expect(page.getByText('Nie znaleziono serii zdjęć.')).toBeVisible();
  await expect(page.getByRole('status')).toContainText('0 serii (0 zdjęć).');

  await showView(page, 'Wszystkie zdjęcia');

  await expect(page.getByTestId('timeline')).toBeVisible();
});

test('keeps the scroll position when switching views', async ({ page }) => {
  await openTimeline(page, EVERY_TENTH);
  await expect(page.getByTestId('timeline')).toBeVisible();
  await page.getByTestId('timeline').evaluate((el) => el.scrollTo(0, 50000));
  // The list renders the rows of the new position after the scroll event.
  await expect.poll(async () => (await topPhoto(page)).name).not.toBe('');
  const inSeries = await topPhoto(page);

  await showView(page, 'Wszystkie zdjęcia');

  await expect.poll(() => photoY(page, inSeries.name)).toBe(inSeries.y);

  await showView(page, 'Serie');

  await expect.poll(() => photoY(page, inSeries.name)).toBe(inSeries.y);
});

test('opens a photo in the viewer with the current view and gap', async ({ page }) => {
  await openTimeline(page, EVERY_TENTH);

  await page.getByRole('button', { name: 'Otwórz IMG_09999.jpg' }).click();
  await showView(page, 'Wszystkie zdjęcia');
  await page.getByRole('button', { name: 'Otwórz IMG_09997.jpg' }).click();

  const opened = (await invokedCommands(page)).filter((c) => c.cmd === 'open_viewer');
  expect(opened.map((c) => c.args)).toEqual([
    { request: { id: 1, scanId: 1, mode: 'series', gap: 10 } },
    { request: { id: 3, scanId: 1, mode: 'all', gap: 10 } },
  ]);
});

test('shows interleaved series of two cameras in one piece each, naming the camera', async ({
  page,
}) => {
  // Four photos 2 s apart; photos 0 and 2 come from one camera, 1 and 3 from another.
  await mockTauri(page, {
    pickedFolder: 'C:\\Zdjęcia',
    scanProgress: [],
    scanResult: { ok: { scanId: 1, photosFound: 4, unreadableEntries: 0, withoutDate: 0 } },
    timeline: { count: 4, newest: '2024-06-01T12:00:06', stepSeconds: 2 },
    order: [0, 2, 1, 3],
    series: [
      { start: 0, len: 2, label: { kind: 'camera', name: 'Canon EOS R6' } },
      { start: 2, len: 2, label: { kind: 'camera', name: 'Pixel 8' } },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto('/');
  await page.getByRole('button', { name: 'Wybierz folder ze zdjęciami' }).click();

  const headers = page.getByRole('heading', { level: 3 });
  await expect(headers).toHaveText([
    '2 zdjęcia · 12:00:02–12:00:06 · Canon EOS R6',
    '2 zdjęcia · 12:00:00–12:00:04 · Pixel 8',
  ]);
  const tiles = page.getByRole('button', { name: /^Otwórz / });
  await expect(tiles).toHaveCount(4);
  const names = await tiles.evaluateAll((els) => els.map((el) => el.getAttribute('aria-label')));
  expect(names).toEqual([
    'Otwórz IMG_00004.jpg',
    'Otwórz IMG_00002.jpg',
    'Otwórz IMG_00003.jpg',
    'Otwórz IMG_00001.jpg',
  ]);
});

test('keeps the series at the top in view when switching to all photos', async ({ page }) => {
  // Fifty single photos come before the first series.
  await openTimeline(page, [{ start: 50, len: 3 }]);
  await expect(page.getByText('IMG_09950.jpg')).toBeVisible();
  const before = await photoY(page, 'IMG_09950.jpg');

  await showView(page, 'Wszystkie zdjęcia');

  await expect(page.getByText('IMG_09950.jpg')).toBeVisible();
  await expect.poll(() => photoY(page, 'IMG_09950.jpg')).toBe(before);
});
