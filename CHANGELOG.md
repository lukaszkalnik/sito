# Changelog

What changed in each release of Sito, from the user's point of view. The section of a version is published as its GitHub release notes.

## v0.16.1 – 2026-12-01

### Fixed

- **On macOS, Sito asks for access to an external or network drive only once per version.** Before, it asked again on every start, and several times in a row, because macOS could not remember the answer for the app. After installing a new version it still asks once, until the app is signed. ([slice 64a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/64a-macos-drive-grant.md))
- **The ⌫ key rejects a photo in the viewer on a Mac**, and so does ⌘⌫ as in Finder. Before, only the Delete key did, which a Mac keyboard sends only with Fn. ([slice 64](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/64-cleanup-from-testing.md))
- The message after rejecting a photo names the folder it really went to: in a folder that already has a rejected-photos folder from another language (e.g. “Rejected” while Sito speaks Polish), it named the current language's folder instead. ([slice 64](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/64-cleanup-from-testing.md))
- After „Przywróć automatyczne grupowanie” in the viewer, the series strip highlights every photo that came back into the series, not only some of them. ([slice 64](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/64-cleanup-from-testing.md))
- The viewer's window title is just „Sito” when it shows no photo (its folder closed in the main window, a load error, or every photo rejected), instead of the last photo's name. ([slice 64](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/64-cleanup-from-testing.md))

## v0.16.0 – 2026-11-30

### New

- **Sito speaks English and German.** Besides Polish, the whole app (both windows, menus, dialogs, the installer) is available in English and German, with each language's dates, numbers and plural forms. Sito follows the system language; „Ustawienia → Język” / “Settings → Language” chooses another one, and both windows switch at once without a restart. The folder for rejected photos is named in the chosen language („Odrzucone”, “Rejected”, „Abgelehnt“), and photos rejected under one language stay rejected after switching. ([slice 22](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/22-english-german-ui.md))
- **Fix series by hand.** Right-click a photo in the grid to split a series before it, take it out of its series, add it to the previous or next series, ungroup a whole series, or give it back to automatic grouping. Edited series stay as you left them whatever the gap, survive rescans, and are marked with a pencil. ([slice 14](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/14-edit-series.md))
- **Edit series in the viewer too**, from its bar, the photo or the series strip, with keys, while you look at the shots closely; the strip and the grid follow. ([slice 59](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/59-edit-series-in-viewer.md))
- **Undo series edits** with „Cofnij” / Ctrl+Z, newest first and mixed with rejections, also after a restart. ([slice 62](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/62-undo-series-edits.md))
- **Cache settings** („Ustawienia → Pamięć podręczna…”): how much space thumbnails may take, how much the cache uses now, and emptying the thumbnails or the photo data. On Windows the cache can be moved off the system drive (for example from C: to D:), and its folder is shown in Explorer or Finder. ([slice 15](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/15-settings.md))
- **„Odśwież” (F5)** reads the open folder again for photos added, moved, renamed or deleted outside Sito, while the grid stays usable. When the viewer's photo is gone from disk, the viewer says so and offers a refresh instead of a load error. Photos moved or renamed outside Sito keep their accepted mark and are not read again in full. ([slice 38](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/38-files-changed-outside.md))

### Improved

- **„Cofnij” undoes only rejections and series edits.** Accepting and un-accepting a photo is taken back with its own button (or A), so Ctrl+Z goes straight to the last rejected photo. ([slice 43](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/43-undo-rejections-only.md))
- **„Co nowego?” shows the release notes formatted**, with headings, lists and bold text, instead of raw Markdown. ([slice 54](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/54-release-notes-markdown.md))
- **On macOS, the update notice has a „Pobierz” button** that opens the new version's release page in the browser. ([slice 41a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/41a-release-page-link.md))
- **The series gap is a number field** („Odstęp w serii”): type the seconds directly, or step them with − / + or the arrow keys. ([slice 61](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/61-gap-number-input.md))
- **Both window bars fit small screens** such as a MacBook's: shorter controls, folder paths cut in the middle so their end stays readable (the full path in a tooltip), the viewer's photo details on two lines, and icon-only buttons in narrow windows. ([slice 48](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/48-compact-toolbar.md), [slice 55](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/55-viewer-toolbar.md))
- **Safer file handling:** moving a photo can never replace another file, not even in a race with another program, and undoing a rejection whose name is taken meanwhile restores the photo under a free name. Photo files are read with size limits, and the file readers were tested against millions of malformed files. ([slice 56](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/56-security-hardening.md), [slice 57](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/57-fuzz-parsers.md), [slice 38](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/38-files-changed-outside.md))

### Fixed

- The viewer could stay on „Wczytywanie zdjęcia…” for good when a folder was opened twice in quick succession. When the main window opens another folder, the viewer now says its folder is no longer open. ([slice 28b](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/28b-viewer-stuck-loading.md))
- On a Mac screen smaller than 1280 × 800, the main window filled the screen after a restart instead of coming back at its remembered size and place. ([slice 28a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/28a-macos-small-screen-restore.md))
- A damaged JPEG claiming a huge picture size could take half a minute and hundreds of MB to make its thumbnail; such files are now refused right away. ([slice 57](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/57-fuzz-parsers.md))
- Pressing Escape to close a menu in the viewer no longer closes the viewer too. ([slice 59](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/59-edit-series-in-viewer.md))

## v0.15.1 – 2026-11-08

### Fixed

- **Hidden macOS files are no longer shown as photos.** On drives formatted for both Windows and macOS (exFAT, FAT32) and on network drives, macOS writes a hidden `._` file next to every file, with the same name and extension. Sito listed these as photos without a picture or date, which inflated the photo count; on one Google Takeout drive that was about 19,000 extra tiles. They are now skipped, also in a folder that was opened with an older version.

## v0.15.0 – 2026-11-05

### New

- **Sito updates itself.** Every time it starts, Sito checks in the background for a newer version and offers it in a notice at the bottom right of the window. On Windows, „Zainstaluj i uruchom ponownie” downloads the update, checks its signature, installs it without admin rights and restarts Sito. „Co nowego?” shows what changed, and „Pomoc → Sprawdź aktualizacje…” checks on demand. On macOS the notice points to the releases page for now. Only the check and the download go over the network, never anything about your photos. This version is the last one you install by hand; from now on updates arrive in the app. ([slice 41](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/41-update-check.md))
- **Each folder reopens where you left it:** at the same photo and in the same view („Serie” / „Wszystkie”), whether you chose another folder or closed Sito. The place is found by photo, so it holds even when the window has another width or photos were rejected in the meantime. Sito remembers this for the 50 folders opened last. ([slice 40](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/40-keep-grid-position.md))

## v0.14.0 – 2026-10-31

### New

- **Accept the keepers of a series.** „Zaakceptuj” in the viewer (or the key A) marks the shown photo as accepted; accepted photos carry a green check in the grid and in the viewer's series strip. Accepting never touches the file, the mark survives restarts, and „Cofnij” / Ctrl+Z undo it like a rejection. ([slice 32](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/32-accept-photo.md), [32a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/32a-accept-test-fixes.md))
- **The main window follows the viewer.** The photo shown in the viewer is framed in the grid, which scrolls to it when it is out of view (after a short pause, so holding an arrow key stays smooth). When the viewer closes, that photo pulses for a few seconds so you find your place. ([slice 36](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/36-grid-follows-viewer.md))

### Improved

- **Several cameras at one event are kept apart:** a series now holds the photos of one camera only, even when two cameras shot the same moment, and is shown in one piece. A series that overlaps another camera's series names its camera in its header (e.g. „· Canon EOS R6”). ([slice 33](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/33-split-by-camera.md))
- **The top bar keeps its height** while Sito works in the background: „Sprawdzanie zmian…” and the EXIF progress float in a small note at the bottom of the window instead of making the bar and the grid jump. ([slice 37](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/37-steady-top-bar.md))

### Fixed

- Choosing another folder could hang at „znaleziono 0 zdjęć” for many minutes while Sito was still checking the previously opened folder for changes (for example after its subfolders were renamed). Opening a folder now stops that check right away, and a long check keeps what it has read if it is stopped or Sito is closed. ([slice 39](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/39-switch-folder-during-refresh.md))

## v0.13.0 – 2026-10-30

### New

- **Zoom in the viewer.** Zoom with the mouse wheel or a touchpad pinch around the pointer, `+`/`-`, `0` to fit and `1` for 100 % (one photo pixel per screen pixel, also with Windows display scaling), or double-click to switch between fit and 100 %. Drag or Shift+arrows to move around. The zoom stays while you step through the shots of one series, so you can compare sharpness at the same spot. ([slice 13](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/13-viewer-zoom.md))
- **Reject into the Recycle Bin.** A new choice in the main window, „Odrzucone zdjęcia do: folderu „Odrzucone” / kosza”, sends rejected photos to the system Recycle Bin instead of the „Odrzucone” folder. Switching to the Recycle Bin asks first and is shown in red while active. „Cofnij” brings photos back from either place, also after a restart. Drives without a Recycle Bin (USB sticks, SD cards, network drives) are refused, so nothing is ever deleted for good. ([slice 34](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/34-reject-to-trash.md))
- **„Odrzuć” shows where the photo goes**, with a folder or Recycle Bin icon. ([slice 34a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/34a-reject-to-trash-test-fixes.md))
- **Resolution and file size in the viewer**, next to the photo's date (RAW photos: file size only). ([slice 13b](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/13b-viewer-photo-details.md))

### Improved

- **First scan of a large Google Takeout folder is much faster**, especially on a USB hard disk: photos are dated from their Takeout date files right away and their EXIF is read in the background, with progress in the status line. ([slice 29](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/29-fast-takeout-scan.md), [29a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/29a-fast-scan-test-fixes.md))
- **Opening a photo in the viewer is near-instant** in folders with tens of thousands of photos; the viewer now loads only the photo it shows instead of the whole timeline. ([slice 30](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/30-lazy-timeline.md))
- **The app stays responsive while a large photo collection loads or reloads:** clicking, scrolling and thumbnails keep working. ([slice 29a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/29a-fast-scan-test-fixes.md))
- **Thumbnails appear faster:** the visible ones load first, top to bottom, and thumbnails of a folder you have left are no longer loaded. ([slice 29a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/29a-fast-scan-test-fixes.md))
- **Portrait photos are shown whole** in the grid instead of cropped to a landscape strip. ([slice 12](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/12-user-feedback-1.md))
- **Clearer viewer controls:** the current photo is clearly marked in the series strip and stays in view while you step through a long series; „Odrzuć” is solid red and set apart from „Cofnij”. ([slice 12](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/12-user-feedback-1.md), [12a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/12a-viewer-test-fixes.md))

### Fixed

- Double-clicking a photo could open two viewer windows, one stuck on a loading spinner that could not be closed. ([slice 13a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/13a-viewer-zoom-test-fixes.md))
- A quick double-click on „Odrzuć” could reject two photos, and holding Delete or Ctrl+Z rejected or restored one photo after another. Each click and each key press now acts once. ([slice 13a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/13a-viewer-zoom-test-fixes.md))
- The background EXIF progress now counts on from where it stopped and updates every second. ([slice 29a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/29a-fast-scan-test-fixes.md))
