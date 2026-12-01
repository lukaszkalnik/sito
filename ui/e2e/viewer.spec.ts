import { expect, test, type Page } from '@playwright/test';

import { invokedCommands, mockTauri, type TauriMock } from './tauri-mock';

// 1×1 grey PNG, served for photos and thumbnails.
const PIXEL = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNoAAAAggCBd81ytgAAAABJRU5ErkJggg==',
  'base64',
);

type PhotoImage = { contentType: string; body: Buffer };

/** Serves every photo as `photoImage` and every thumbnail as a pixel. */
async function serveImages(page: Page, photoImage: PhotoImage) {
  await page.route('http://photo.localhost/**', (route) =>
    route.fulfill({ status: 200, ...photoImage }),
  );
  await page.route('http://thumb.localhost/**', (route) =>
    route.fulfill({ status: 200, contentType: 'image/png', body: PIXEL }),
  );
}

// 30 photos (IMG_00030 is id 0); series of 3 at ids 0–2, 10–12 and 20–22.
async function openViewer(
  page: Page,
  id: number,
  mode: 'series' | 'all',
  photoImage: PhotoImage = { contentType: 'image/png', body: PIXEL },
  more: Partial<TauriMock> = {},
) {
  await serveImages(page, photoImage);
  await startViewer(page, id, mode, more);
}

/** Opens the viewer on photo `id`, with the images already served. */
async function startViewer(
  page: Page,
  id: number,
  mode: 'series' | 'all',
  more: Partial<TauriMock> = {},
) {
  await mockTauri(page, {
    pickedFolder: null,
    scanProgress: [],
    scanResult: { err: { code: 'internal' } },
    timeline: { count: 30, newest: '2024-06-01T12:00:00', stepSeconds: 1200 },
    series: { every: 10, size: 3 },
    viewerRequest: { id, scanId: 5, mode, gap: 10 },
    ...more,
  });
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.goto('/?window=viewer');
}

const photo = (page: Page, name: string) => page.getByRole('img', { name });

test('shows the photo and its series, and opens photos from the strip', async ({ page }) => {
  await openViewer(page, 1, 'series');

  await expect(photo(page, 'IMG_00029.jpg')).toHaveAttribute(
    'src',
    'http://photo.localhost/1?scan=5',
  );
  const strip = page.getByRole('navigation', { name: 'Zdjęcia w serii' });
  await expect(strip.getByRole('button')).toHaveCount(3);
  await expect(strip.getByRole('button', { name: 'IMG_00029.jpg' })).toHaveAttribute(
    'aria-current',
    'true',
  );

  await strip.getByRole('button', { name: 'IMG_00028.jpg' }).click();

  await expect(photo(page, 'IMG_00028.jpg')).toHaveAttribute(
    'src',
    'http://photo.localhost/2?scan=5',
  );
  await expect(strip.getByRole('button', { name: 'IMG_00028.jpg' })).toHaveAttribute(
    'aria-current',
    'true',
  );
  // The viewer asks for one photo at a time, never for the whole timeline.
  const commands = (await invokedCommands(page)).map(({ cmd }) => cmd);
  expect(commands).toContain('get_viewer_photo');
  expect(commands).not.toContain('get_timeline');
  expect(commands).not.toContain('get_series');
});

test('steps into the next series in the series view', async ({ page }) => {
  await openViewer(page, 2, 'series');
  await expect(photo(page, 'IMG_00028.jpg')).toBeVisible();

  await page.keyboard.press('ArrowRight');

  await expect(photo(page, 'IMG_00020.jpg')).toBeVisible();
  await page.getByRole('button', { name: 'Poprzednie zdjęcie' }).click();
  await expect(photo(page, 'IMG_00028.jpg')).toBeVisible();
});

test('steps to single photos in the all view, without a strip', async ({ page }) => {
  await openViewer(page, 2, 'all');
  await expect(photo(page, 'IMG_00028.jpg')).toBeVisible();

  await page.getByRole('button', { name: 'Następne zdjęcie' }).click();

  await expect(photo(page, 'IMG_00027.jpg')).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Zdjęcia w serii' })).toHaveCount(0);
});

test('says when a date was corrected in Google Photos', async ({ page }) => {
  for (const host of ['photo', 'thumb']) {
    await page.route(`http://${host}.localhost/**`, (route) =>
      route.fulfill({ status: 200, contentType: 'image/png', body: PIXEL }),
    );
  }
  await mockTauri(page, {
    pickedFolder: null,
    scanProgress: [],
    scanResult: { err: { code: 'internal' } },
    timeline: {
      entries: [
        {
          id: 0,
          name: 'skan_babcia.jpg',
          relativeDir: '1976',
          relativePath: '1976\\skan_babcia.jpg',
          takenAt: '1976-07-01T12:00:00',
          timeSource: 'takeoutCorrected',
          format: 'jpeg',
        },
      ],
    },
    viewerRequest: { id: 0, scanId: 5, mode: 'all', gap: 10 },
  });
  await page.goto('/?window=viewer');

  await expect(page.getByText('data poprawiona w Google Photos')).toBeVisible();
  await expect(page.getByText('1 lipca 1976', { exact: false })).toBeVisible();
});

test('keeps the step buttons in place between series and single photos', async ({ page }) => {
  // Photo 1 is in a series (with a strip), photo 3 is a single photo.
  await openViewer(page, 1, 'all');
  const next = page.getByRole('button', { name: 'Następne zdjęcie' });
  const inSeries = await next.boundingBox();

  await next.click();
  await next.click();
  await expect(page.getByRole('navigation', { name: 'Zdjęcia w serii' })).toHaveCount(0);
  const single = await next.boundingBox();

  expect(single?.y).toBe(inSeries?.y);
});

test('shows a spinner while a photo is slow to load', async ({ page }) => {
  await serveImages(page, { contentType: 'image/png', body: PIXEL });
  let release: () => void = () => {};
  const slow = new Promise<void>((resolve) => (release = resolve));
  // Held before the viewer starts: it fetches the next photo ahead, and a
  // copy fetched before the hold would show at once, without a spinner.
  await page.route('http://photo.localhost/2**', async (route) => {
    await slow;
    await route.fulfill({ status: 200, contentType: 'image/png', body: PIXEL });
  });
  await startViewer(page, 1, 'all');

  await page.getByRole('button', { name: 'Następne zdjęcie' }).click();

  const spinner = page.getByRole('status', { name: 'Wczytywanie zdjęcia…' });
  await expect(spinner).toBeVisible();
  release();
  await expect(spinner).toHaveCount(0);
});

// A 2000×1500 photo, so the viewer has something to zoom into.
const LARGE_PHOTO = {
  contentType: 'image/svg+xml',
  body: Buffer.from(
    '<svg xmlns="http://www.w3.org/2000/svg" width="2000" height="1500">' +
      '<rect width="2000" height="1500" fill="#357"/><circle cx="1000" cy="750" r="400" fill="#eb5"/></svg>',
  ),
};

test('zooms to 100 %, keeping the zoom within a series only', async ({ page }) => {
  // Photos 1 and 2 are in one series, photo 10 starts the next one.
  await openViewer(page, 1, 'series', LARGE_PHOTO);
  await expect(photo(page, 'IMG_00029.jpg')).toBeVisible();
  const zoom = page.getByRole('group', { name: 'Powiększenie' });
  await expect(zoom).toHaveCount(0);

  await page.keyboard.press('1');
  await expect(zoom).toContainText('100%');
  const box = await photo(page, 'IMG_00029.jpg').boundingBox();
  expect(box?.width).toBe(2000);

  await page.keyboard.press('ArrowRight');
  await expect(photo(page, 'IMG_00028.jpg')).toBeVisible();
  await expect(zoom).toContainText('100%');

  await page.keyboard.press('ArrowRight');
  await expect(photo(page, 'IMG_00020.jpg')).toBeVisible();
  await expect(zoom).toHaveCount(0);
});

test('switches between fit and 100 % with a double-click', async ({ page }) => {
  await openViewer(page, 1, 'series', LARGE_PHOTO);
  const shown = photo(page, 'IMG_00029.jpg');
  await expect(shown).toBeVisible();
  const zoom = page.getByRole('group', { name: 'Powiększenie' });

  await shown.dblclick();
  await expect(zoom).toContainText('100%');

  await shown.dblclick();
  await expect(zoom).toHaveCount(0);
});

test('pans with Shift+arrows without stepping to another photo', async ({ page }) => {
  await openViewer(page, 1, 'series', LARGE_PHOTO);
  const shown = photo(page, 'IMG_00029.jpg');
  await expect(shown).toBeVisible();
  await page.keyboard.press('1');
  const before = await shown.boundingBox();

  await page.keyboard.press('Shift+ArrowRight');

  await expect.poll(async () => (await shown.boundingBox())?.x).toBeLessThan(before?.x ?? 0);
  await expect(shown).toBeVisible();
});

test('says when the photo is gone from the folder and refreshes it', async ({ page }) => {
  await page.route('http://photo.localhost/**', (route) => route.fulfill({ status: 410 }));
  await mockTauri(page, {
    pickedFolder: null,
    scanProgress: [],
    scanResult: { ok: { scanId: 5, photosFound: 30, unreadableEntries: 0, withoutDate: 0 } },
    timeline: { count: 30, newest: '2024-06-01T12:00:00', stepSeconds: 1200 },
    viewerRequest: { id: 4, scanId: 5, mode: 'all', gap: 10 },
    vanished: 'photo',
  });
  await page.goto('/?window=viewer');

  const alert = page.getByRole('alert');
  await expect(alert).toHaveText(
    /^Tego zdjęcia nie ma już w otwartym folderze – zostało przeniesione, zmieniło nazwę lub usunięto je\./,
  );
  await alert.getByRole('button', { name: 'Odśwież folder' }).click();

  const refreshes = (await invokedCommands(page)).filter((c) => c.cmd === 'refresh_folder');
  expect(refreshes).toHaveLength(1);
});

test('undoes an edit made in the main window and keeps its photo', async ({ page }) => {
  // The main window took IMG_00027 (id 3) out of the series of ids 0–2.
  const seriesBefore = [
    { start: 0, len: 4 },
    { start: 10, len: 3 },
    { start: 20, len: 3 },
  ];
  await openViewer(page, 1, 'series', undefined, {
    madeEdits: [{ edit: 'remove', photo: 3, changed: [3], seriesBefore }],
  });
  const strip = page.getByRole('navigation', { name: 'Zdjęcia w serii' });
  await expect(strip.getByRole('button')).toHaveCount(3);

  await page.keyboard.press('Control+z');

  await expect(page.getByTestId('toast')).toHaveText('Cofnięto wyjęcie IMG_00027.jpg z serii');
  await expect(strip.getByRole('button')).toHaveCount(4);
  await expect(photo(page, 'IMG_00029.jpg')).toBeVisible();
  await expect(strip.getByRole('button', { name: 'IMG_00027.jpg' })).toHaveClass(
    /viewer-strip-item--pulsed/,
  );
  await expect(strip.getByRole('button', { name: 'IMG_00028.jpg' })).not.toHaveClass(
    /viewer-strip-item--pulsed/,
  );
});
