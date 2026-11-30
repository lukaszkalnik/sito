---
status: ⬜ not started
---

# Slice 23 – macOS polish

Moved from the roadmap; concept and plan when the slice starts.

## Idea

Restoring from the macOS trash, macOS-specific fixes. Signing and notarization moved to [slice 50](50-macos-code-signing.md) (2026-11-07), the Mac App Store is [slice 51](51-mac-app-store.md).

## Notes

- Viewer zoom ([slice 13](13-viewer-zoom.md)): WebView2 sends a touchpad pinch as Ctrl+wheel, which the viewer handles. WKWebView sends a pinch as `gesturestart`/`gesturechange`/`gestureend` events instead, so pinch-to-zoom needs those handled on macOS.
- Main window bar (noted by the user on 2026-11-07): „Wybierz inny folder” does not look like a native macOS button. [Slice 48](48-compact-toolbar.md) restyled the main window bar: „Wybierz inny folder” and „Cofnij” are icon buttons, „Widok” is a dropdown, and all its buttons and dropdowns share one bordered look. [Slice 55](55-viewer-toolbar.md) gave the viewer bar the same look (in dark values). What is left here: check that look on macOS, in both bars.
- Trash confirmation dialog (noted by the user on 2026-11-13), shown when „Kosz” is chosen as the reject destination:
  - Mainly its buttons „Anuluj” and „Tak, do kosza”: they are small, flat grey pills that do not look like native macOS dialog buttons (no proper default/primary button, plain browser-style focus ring). Restyle them to fit macOS, ideally with the shared control look from [slice 48](48-compact-toolbar.md). Check the buttons of the other dialogs too (`LicensesDialog`, `ReleaseNotesDialog`) and give all dialogs one button style.
  - Its text (`destination.confirmText` in `pl.json`) says „Zdjęcia trafią do Kosza systemu Windows” on macOS too (and `en.json` / `de.json` the Windows Recycle Bin, from [slice 22](22-english-german-ui.md)); in English the other texts naming the trash say “Recycle Bin” and need “Trash” on macOS. It needs a per-platform text (macOS: just „do Kosza”). It also promises that „Cofnij” restores them, which is not true on macOS until restoring from the trash works (see Undo from the trash below); until then the macOS text should say to restore from the Trash by hand.
- Key names (noted on 2026-12-01, from [slice 64](64-cleanup-from-testing.md)): tooltips and docs name the Windows keys („Odrzuć … (Delete)”, „Cofnij ostatnią zmianę (Ctrl+Z)”). On macOS they should show the Mac's symbols (⌫, ⌘Z), e.g. a label per shortcut and platform derived from `ui/src/shortcuts/keymap.ts`. Slice 64 made ⌫ and ⌘⌫ reject; the labels are left for here.

## Builds on

- Auto update ([slice 41](41-update-check.md), [slice 42](42-zero-click-update.md)): the update manifest already lists a macOS bundle; enabling the install path on macOS is part of [slice 50](50-macos-code-signing.md).
- Undo from the trash ([slice 43](43-undo-rejections-only.md)): until macOS can restore from the trash, „Cofnij” skips trash moves there and looks inactive when only those are left (a click shows a toast saying to restore from the Trash by hand). Once restoring works, `TRASH_RESTORE` in `crates/core/src/trash.rs` becomes `Supported` and those entries are undoable again. One way to try: remember where macOS put each file in the Trash and move it back; check whether the Trash's privacy protection allows that without Full Disk Access.
- Menu languages ([slice 22](22-english-german-ui.md)): the bundle lists its localizations (`src-tauri/Info.plist`: pl, en, de). Check on the Mac whether the items of Tauri's default menu (the submenus File, Edit, View, Window, Help and the predefined items Hide, Quit, …) follow the UI language; Tauri names the submenus in English itself, so they probably need Sito's own labels (`src-tauri/src/menu/labels.rs`) and a rebuild on a language switch like the rest of the menu.
- Real-app e2e tests ([slice 28](28-real-app-e2e.md), planned): the WebdriverIO suite in `e2e-app/` also runs on `macos-latest`, through the embedded WebDriver (`tauri-plugin-wdio-webdriver`, cargo feature `e2e`, never shipped). macOS fixes here can come with a spec there (e.g. the trash confirmation's per-platform text). Once restoring from the trash works, slice 28's reject spec is where a trash round trip would be tested on macOS and Windows. Pinch-to-zoom (gesture events) is probably beyond the embedded driver's input; check before relying on it.
