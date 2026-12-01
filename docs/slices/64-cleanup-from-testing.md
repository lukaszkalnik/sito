---
status: ✅ done
---

# Slice 64 – Cleanup from testing on 2026-11-30

Collected by Claude while testing slices 15, 22, 28b, 41, 54, 59, 61 and 62 in the real app on macOS (2026-11-30); each point is outside the slice it was found in. Plan written and approved on 2026-12-01; implemented and tested in the real app on macOS the same day (see Outcome). Knowledge moved to docs/domain (languages, rejecting, timeline, grouping, photos); the open question of point 6 moved to slice 50.

## Points

1. **Toast names the wrong rejected folder.** In a folder that already has `Rejected` (made under English), a rejection under Polish moves the photo into `Rejected` (reused, as [slice 22](22-english-german-ui.md) decided), but the toast says „canon_12-00-02.jpg → Odrzucone”. The message names the current language's folder instead of the one the photo went to. It should name the real destination (the backend knows it).
2. **⌫ does not reject on a Mac.** The reject shortcut is `Delete` (`ui/src/shortcuts/keymap.ts`), which a Mac keyboard only sends with Fn; the key labelled „delete” sends `Backspace`. On macOS ⌫ (and perhaps ⌘⌫, as in Finder) should reject. The keymap allows one key per action (checked by a test), so this needs a per-platform key or a second key; may fit with [slice 23](23-macos-polish.md).
3. **Restore does not pulse every photo that came back into the strip.** In the viewer, after a cut (P), a take-out (W) and „Rozdziel serię” on the part after the cut, „Przywróć automatyczne grupowanie” on that photo brings back the whole series, but the strip pulses only the photos of that part, not the other part of the cut (P4060423, P4060422 in the test). `visibly_changed` (`crates/core/src/series/changed.rs`) matches the restored series to the other part, so those photos count as not moved. From the restored photo's point of view they did come back ([slice 59](59-edit-series-in-viewer.md) says the photos that came back pulse). Decide whether the viewer pulses relative to the shown photo's series before the restore.
4. **Viewer title after its folder is closed.** When another folder is opened in the main window, the viewer shows „Ten folder nie jest już otwarty w oknie głównym…” ([slice 28b](28b-viewer-stuck-loading.md)), but its window title still names the previous photo („P4060426.JPG – Sito”). It should show just „Sito”.
5. **An unexplained mocked e2e failure.** The first `npm run e2e` on 2026-11-30 (after the Escape fix of slice 59) exited with an error; which test failed was not captured, and three reruns passed (137 of 137). Run the suite repeatedly (e.g. `--repeat-each`) to find a flaky test, and fix its cause (CLAUDE.md: always fix a flaky test).
6. **Three drive access prompts after an update on macOS.** Found by the user on 2026-12-01 after installing v0.16.0 over 0.15.1 on the Mac (last folder on a portable drive): macOS asked three times in a row whether Sito may access the removable volume. That it asks again at all is expected while the app is only ad-hoc signed (its identity changes with every build, see [slice 50](50-macos-code-signing.md)); that it asks three times is not. Probable cause: on start, several threads touch the drive before the first prompt is answered (reopening the last folder, the background refresh, thumbnails, the EXIF pass), and each blocked access raises its own prompt. Check which accesses raise them (reset with `tccutil reset SystemPolicyRemovableVolumes io.github.lukaszkalnik.sito`, or install a new debug bundle) and make Sito touch the opened folder once, waiting for that access, before starting parallel work, so the user is asked once.

## Plan

One commit per point (each with its tests), in this order: the small UI fixes first, the flaky test as soon as it is found, the drive prompts last since they need experiments on the Mac.

### 1. The toast names the folder the photo went to

- `reject_in` (`src-tauri/src/reject.rs`) learns the destination folder from `folder::reject`, which returns the parent folder's name of `rejected.path` (the real name on disk, also `rejected` in another letter case) instead of `()`.
- `RejectedDto` gets `to: RejectedToDto`, an enum serialized as `{ kind: 'folder', folder: string } | { kind: 'trash' }` (a folder name only exists for the folder). The TS `Rejected` mirrors it, parsed in `reject/api.ts`.
- The toast picks its text from `rejected.to` instead of the destination asked for: `reject.done` becomes „{{name}} → {{folder}}” in all three languages (`doneTrash` stays). `DONE_KEYS` in `ViewerApp.tsx` goes away.
- Tests: Rust unit test of `reject_in` in a folder that already has `Rejected` while the language asks for `Odrzucone` (the DTO names `Rejected`); Vitest of the toast text for both kinds; the mocked e2e mock returns the new DTO, and `languages.spec.ts` gets a case of a reused folder of another language.
- Domain: [languages.md](../domain/languages.md#the-rejected-folder) says the toast names the folder the photo went to (the messages about a shortcut folder keep naming the current language's folder).

### 2. ⌫ rejects (stays in this slice)

Checked [slice 23](23-macos-polish.md): it is far down the roadmap, and ⌫ not rejecting makes the viewer's main key unusable on every Mac keyboard now, so the key itself is fixed here. What fits slice 23 is the platform's names of keys in tooltips and docs (⌫, ⌘Z instead of „Delete”, „Ctrl+Z”); that is added to slice 23 as a note.

- `KEYMAP` maps each action to a non-empty list of shortcuts (`readonly [Shortcut, ...Shortcut[]]`); the first is the one shown in labels (`SeriesMenu`). `matches`/`actionOf` check every shortcut of an action.
- `reject`: `Delete`, `Backspace`, and `Backspace` with the primary modifier (⌘⌫ moves to the trash in Finder). On every platform: the viewer has no text field, so Backspace has no other meaning there, and the keymap stays one table without platform checks.
- The keymap test changes from „one key per action” to „no shortcut belongs to two actions”; `useShortcuts` tests: ⌫ and ⌘⌫ reject, a held ⌫ rejects once. CLAUDE.md's accessibility rule is updated to match.
- The tooltip „(Delete)” stays for now (Delete still works on a Mac with Fn); see the note for slice 23.
- Domain: [timeline.md](../domain/timeline.md) (keys of the viewer, held keys) and [rejecting.md](../domain/rejecting.md) name ⌫.

### 3. Restore in the viewer pulses every photo that came back into the strip

The viewer's strip shows the shown photo's series, so what „came back” is relative to that series, not to the best-matching series before.

- Core (`crates/core/src/series/changed.rs`): a new `joined(all, removed, max_gap, before, after, anchor) -> Vec<usize>`: positions of the photos in `anchor`'s series after that were not in its series before (a single photo's series before is just itself); removed photos never listed. Unit tests: the case from testing (cut + take-out + ungroup of one part, then restore from it), restore from a photo already in the largest part (lists the other parts), restore of an unedited series (nothing), anchor single before and after (nothing), a removed photo in the restored series.
- `edit_in` (`src-tauri/src/series/edit.rs`): for `Restore`, `changed` is `visibly_changed` plus `joined` for the edited photo (deduplicated, newest first). Other edits and undo keep `visibly_changed` (the grid does not pulse after an edit, and undo keeps the grid's rule). The edited photo is the shown one or a thumbnail of its strip, so both are in the same series before the restore.
- Rust test in `series/edit.rs` for the restore case; the doc comment of `EditedDto::changed` says what restore adds.
- Domain: [timeline.md](../domain/timeline.md) (after „Przywróć automatyczne grupowanie” the strip pulses every photo that was not in the shown photo's series before) and [grouping.md](../domain/grouping.md) where it lists what an edit points out.

### 4. Viewer title without a photo

- The window title is set in one place, `ViewerPage`: the photo's „<name> – Sito” when a photo is ready, „Sito” for `scanReplaced`, `error` and the empty viewer (every photo rejected); while loading it keeps the previous title, so stepping does not flicker. The effect in `PhotoViewer` moves there.
- Vitest (`ViewerApp.test.tsx`): the title becomes „Sito” after `scanReplaced`, after a load error and when the last photo is rejected; it names the photo once one is shown again.

### 5. The flaky mocked e2e test

- Run the mocked suite repeatedly (`npx playwright test --repeat-each=10`, run on 2026-12-01 while planning: all 1370 runs passed, 40 skipped as always, 7.3 min, so the failure was not reproduced), find the failing test, find its cause (a race in the test or in the app), and fix it in its own `fix:`/`test:` commit with a deterministic regression test where the cause is in the app.
- If ten repeats pass, repeat with the suite under load (`--workers` at the CPU count, a CPU-heavy job alongside) and with the tests touched by slice 59 (`viewer-series-edit`, the Escape fix) at `--repeat-each=50`. If nothing fails, write that down here with the runs made, and keep the point open for the next failure, with the trace (`retain-on-failure`) as the first thing to read.

### 6. One drive access prompt on macOS

First find out what raises the prompts, then fix it:

- **Experiment** with a debug bundle and a folder on a removable drive as the last folder, resetting the permission before each start (`tccutil reset SystemPolicyRemovableVolumes io.github.lukaszkalnik.sito`), with debug logging of every first access: `path.is_dir()` in `cached_timeline`, the background refresh walk, the `thumb:` protocol (thumbnails not in the cache read the file), the EXIF pass. Note which calls block until the prompt is answered and which fail at once, and how many prompts appear.
- **Fix (expected shape, refined by the experiment):** opening a folder first makes one access that macOS asks about (listing the folder, e.g. reading its first entry) on one thread and waits for it, before the cached timeline is shown and before any parallel work starts (refresh, EXIF pass, thumbnails). The `thumb:`/`photo:` protocols of a folder wait for that access too (a gate in `AppState` per opening), so a thumbnail request cannot raise its own prompt. If the user denies access, the folder fails to open with the existing error for an unreadable folder.
- The gate lives in `src-tauri` (it is about threads and the OS prompt, not domain logic); a unit test checks that work waiting on the gate starts only after it opens. The prompt itself can only be tested by hand on the Mac (written down in „Testing”).
- Domain: a line in [photos.md](../domain/photos.md) or [security.md](../domain/security.md) on macOS asking once for a removable or network volume.

## Outcome

1. Done: the toast names the folder from the backend's answer (`RejectedDto.to`).
2. Done: ⌫ and ⌘⌫ (Ctrl+⌫) reject; the keymap allows several shortcuts per action.
3. Done: `joined` in `crates/core/src/series/changed.rs`; a restore adds the photos that came into the edited photo's series to `changed`. Restoring a single photo now also pulses the rest of its series (they all came into its strip).
4. Done: the title is set in `ViewerPage`/`EmptyViewer` from the viewer's state.
5. **Flaky mocked e2e tests found and fixed.** Ten plain repeats (2026-12-01, 1370 runs) passed. Under load (`--repeat-each=5 --workers=8` with four CPU-burning processes alongside) five tests failed, all from timing assumptions in the tests, none from a race in the app:
   - `scan.spec.ts` (picks a folder…): the scanning state lasted only the mock's 300 ms of wall time and could be missed. The mock can now hold `start_scan` (`scanHeld`, released with `releaseScan`).
   - `viewer.spec.ts` (spinner while a photo is slow): the viewer fetches the next photo ahead; when that happened before the test held photo 2, the image was cached and no spinner showed. Photo 2 is now held before the viewer starts.
   - `viewer-toolbar.spec.ts` (bar one height…): opens ten pages in one test and ran out of its 30 s; marked `test.slow()`.
   - `cache-settings.spec.ts` (moves the cache…): the mocked move ran on 1.5 s timers inside a 5 s assertion. The move now advances one step per `stepCacheMove` from the test.
   - `series.spec.ts` (keeps the scroll position…), and the same pattern in `gap.spec.ts`: the top photo was read right after `scrollTo`, before the virtualized list rendered the rows of the new position. They now poll until a photo is there.
   
   After the fixes: the whole suite five times under the same load (690 runs) and the slice 59 tests (`viewer-series-edit`, `series-edit`) 50 times (800 runs), all green. The mock's option types moved to `ui/e2e/tauri-mock-options.ts` (the mock passed the file-length limit).
6. **The experiment did not confirm the planned cause; no gate was built.** On 2026-12-01, with the permission reset (`tccutil reset SystemPolicyRemovableVolumes io.github.lukaszkalnik.sito`) and a debug bundle reopening a 34 000-photo folder on an external SSD, logging every first access:
   - `path.is_dir()` (a stat) does not ask and does not wait.
   - The background refresh's folder walk waits until the prompt is answered (15 s in the first run).
   - Cached thumbnails never touch the drive; thumbnails not in the cache read the photo and wait too. With the grid scrolled to uncached photos before answering, three threads waited at once (the refresh and both thumbnail workers), and macOS still showed **one** prompt (counted by the user), releasing all three together.
   
   So parallel work at start does not multiply the prompt, and making the opening wait for one access first would not change what the user sees. The three prompts after the update to v0.16.0 (installed from the DMG over 0.15.1) have another, still unknown cause; candidates are the install itself (Finder copying over the old app, a still running old version) or the first start of a newly copied app. Next step: count the prompts when the next release is installed the same way, with the last folder on the external drive, and on its second start. Signing the app ([slice 50](50-macos-code-signing.md)) keeps the grant across updates anyway, so the point moves there.

## Real-app test (2026-12-01, macOS, debug bundle)

In a test folder (five copies of one Canon photo, a Pixel photo, an existing `Rejected` folder) under Polish: cut before c, take out d, „Rozdziel serię” on c, then in the viewer on c „Przywróć automatyczne grupowanie”: the strip shows all five and every thumbnail pulses, also a and b, which had kept their series. ⌫ on c: „P406042c.jpg → Rejected”, the photo went into `Rejected`; ⌘⌫ on d: „P406042d.jpg → Rejected”; ⌘Z twice brought both back. With the viewer open, opening Extreme SSD in the main window: the viewer shows „Ten folder nie jest już otwarty w oknie głównym…” with the title „Sito”. Language, gap and view were restored; the action log's test entries (18–23) only concern the test folder, the rejections undone and the edits ended in a restore. Drive prompts: see point 6. Not tested here: Windows (keys, toast and title are platform-independent).

## Testing

- Unit and mocked e2e tests as above; real-app test on macOS (debug bundle): reject in a folder with `Rejected` under Polish (toast „… → Rejected”), ⌫ and ⌘⌫ in the viewer, the restore case from point 3 with the strip pulsing P4060423/P4060422, the viewer's title after opening another folder, and the drive prompt with a reset permission (expected: one prompt). Take back every test edit afterwards and check the action log.
- Not testable here: Windows (keys and toast are platform-independent; the drive gate is a no-op cost there).
