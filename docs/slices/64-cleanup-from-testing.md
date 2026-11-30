---
status: 📝 concept drafted
---

# Slice 64 – Cleanup from testing on 2026-11-30

Collected by Claude while testing slices 15, 22, 28b, 41, 54, 59, 61 and 62 in the real app on macOS (2026-11-30); each point is outside the slice it was found in. Plan when the slice starts.

## Points

1. **Toast names the wrong rejected folder.** In a folder that already has `Rejected` (made under English), a rejection under Polish moves the photo into `Rejected` (reused, as [slice 22](22-english-german-ui.md) decided), but the toast says „canon_12-00-02.jpg → Odrzucone”. The message names the current language's folder instead of the one the photo went to. It should name the real destination (the backend knows it).
2. **⌫ does not reject on a Mac.** The reject shortcut is `Delete` (`ui/src/shortcuts/keymap.ts`), which a Mac keyboard only sends with Fn; the key labelled „delete” sends `Backspace`. On macOS ⌫ (and perhaps ⌘⌫, as in Finder) should reject. The keymap allows one key per action (checked by a test), so this needs a per-platform key or a second key; may fit with [slice 23](23-macos-polish.md).
3. **Restore does not pulse every photo that came back into the strip.** In the viewer, after a cut (P), a take-out (W) and „Rozdziel serię” on the part after the cut, „Przywróć automatyczne grupowanie” on that photo brings back the whole series, but the strip pulses only the photos of that part, not the other part of the cut (P4060423, P4060422 in the test). `visibly_changed` (`crates/core/src/series/changed.rs`) matches the restored series to the other part, so those photos count as not moved. From the restored photo's point of view they did come back ([slice 59](59-edit-series-in-viewer.md) says the photos that came back pulse). Decide whether the viewer pulses relative to the shown photo's series before the restore.
4. **Viewer title after its folder is closed.** When another folder is opened in the main window, the viewer shows „Ten folder nie jest już otwarty w oknie głównym…” ([slice 28b](28b-viewer-stuck-loading.md)), but its window title still names the previous photo („P4060426.JPG – Sito”). It should show just „Sito”.
5. **An unexplained mocked e2e failure.** The first `npm run e2e` on 2026-11-30 (after the Escape fix of slice 59) exited with an error; which test failed was not captured, and three reruns passed (137 of 137). Run the suite repeatedly (e.g. `--repeat-each`) to find a flaky test, and fix its cause (CLAUDE.md: always fix a flaky test).
