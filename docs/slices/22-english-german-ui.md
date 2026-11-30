---
status: 🧪 ready for testing
release: v0.16.0
---

# Slice 22 – English and German UI

Brought forward on 2026-11-20 at the user's request, before [slice 15](15-settings.md); plan written and approved by the user the same day (all suggestions taken). Implemented on 2026-11-20/21 in a cloud session (see [Progress](#progress)); its knowledge moved to [Languages](../domain/languages.md). Ready for testing in the real app on the user's machine (see [Testing](#testing)); not tried in the real app yet.

## Idea

UI translations in English and German next to Polish (`en.json`, `de.json`), with dates and numbers formatted for the chosen language and correct plural rules. The language follows the system language by default and can be changed by the user; a test checks that every key exists in all three files. The rejected folder is named in the chosen language too (`Odrzucone` / `Rejected` / `Abgelehnt`); scans recognise all three names, so photos rejected under one language stay rejected after switching.

## Try

Start Sito on a system set to English, then German: every screen (main window, viewer, menus, dialogs, toasts, the update notice, the licenses) is in that language, with its dates, numbers and plurals („1 photo”, „2 photos”; „1 Foto”, „2 Fotos”). Switch the language in the menu while both windows are open: both change at once, without a restart. Reject a photo under English, switch to Polish, refresh: the photo stays hidden, the next rejection in that folder goes into the same `Rejected` folder, and „Cofnij” brings both back.

## Builds on

- `ui/src/i18n/index.ts` (i18next, one `pl` resource) and `pl.json` (about 200 keys, 3 of them with plural forms); `Intl` formatters fixed to `pl-PL` in `timeline/format.ts`, `viewer/photoDetails.ts`, `viewer/ZoomBadge.tsx`, `update/UpdateNotice.tsx`; `<html lang="pl">` in `ui/index.html`.
- `REJECTED_DIR` (`crates/core/src/scan.rs`), recognised in any letter case by the scan and the cached timeline; rejecting creates it in the photo's folder ([Rejecting](../domain/rejecting.md)).
- The native menu in `src-tauri/src/about.rs`, whose labels are Polish constants waiting for this slice.
- The NSIS installer with one language (Polish, own strings in `src-tauri/installer/Polish.nsh`).

## Concept

### Which language

- **Languages:** Polish, English, German. Any other system language gets English.
- **Default: the system language**, read on the Rust side (`sys-locale` crate, MIT OR Apache-2.0: `GetUserDefaultLocaleName` on Windows, the preferred languages on macOS). Not `navigator.language`: WKWebView on macOS reports the app bundle's localization (English unless the bundle lists others), not the user's language, and WebView2 can follow Edge's own language setting.
- **The user's choice** („Język systemu”, „Polski”, „English”, „Deutsch”; each language named in itself, „Język systemu” translated) is a setting kept by the backend, since Rust needs the language before the webview loads (the menu) and for every rejection (the folder name). It is stored in a new `settings` table (key → value) of `sito.db`, added by a numbered migration in `crates/core`; slice 15 (cache location, which cannot live in the cache) can keep its settings there too. The reject destination stays in `localStorage` as it is.
- **Switching** applies at once in both windows: the backend saves the choice, rebuilds the menu and tells every window (`language-changed`), which calls `i18n.changeLanguage` and sets `<html lang>`. No restart.

### Where the user switches it

There is no settings screen yet (slice 15 builds it). Recommended: a **„Ustawienia” menu with a „Język” submenu** of radio items, in the native menu next to „Pomoc” (Windows); on macOS in the app menu („Sito → Ustawienia → Język”), where settings live there. Slice 15 then adds „Ustawienia…” (the screen) to the same menu and may show the language there as well. The main window's bar stays as it is (it is full and one row at 900 px).

Alternative: only follow the system language, with no choice in the app. Simpler, but a user on a German system cannot get Polish.

### Dates and numbers

- Each language has a default locale: `pl-PL`, `en-GB`, `de-DE`. When the system locale has the same language as the UI (e.g. `en-US`, `de-AT`), the system locale is used instead, so an American user gets American dates and a Swiss user Swiss numbers. All three show 24-hour times.
- The `Intl` formatters fixed to `pl-PL` become per-locale (built once per locale, in one module of the i18n feature).
- Plurals: i18next already picks forms with `Intl.PluralRules`; English and German need `_one` / `_other`, Polish `_one` / `_few` / `_many` / `_other`.

### Texts

- `en.json` and `de.json` with every key of `pl.json`. Each language uses its own quotation marks („…” in Polish, “…” in English, „…“ in German) and its own name for the trash („Kosz”, “Recycle Bin” on Windows / “Trash” on macOS, „Papierkorb”).
- **A test** checks that the three files have the same keys, plural-aware: a key with plural forms has exactly the forms its language's `Intl.PluralRules` needs, and every `{{placeholder}}` of the Polish text appears in the others.
- **Missing keys never show raw:** in tests, i18next reports a missing key as a failure.
- **Wider texts:** German labels are often longer. The bar must stay one row at 900 px and the viewer's narrow-window rule is measured with its widest label („Cofnij akceptację”); both are checked again with the German and English labels, and wordings are shortened where they do not fit.
- **Keys stay the same in every language** (P, W, A, Delete, …), even though P and W are named after Polish words: one keymap, one key per action. The menus show the keys next to their entries.
- **The native menu's labels** („Pomoc”, „Licencje…”, „Sprawdź aktualizacje…”, the new „Ustawienia” / „Język”) live in a small table per language in `src-tauri` (the webview's translation files cannot reach a native menu), with a test that every label exists in all three.
- German texts are written by Claude; the user (or a native speaker) reviews them before the release.

### The rejected folder

- A rejection goes into a rejected folder in the photo's folder. Names: `Odrzucone`, `Rejected`, `Abgelehnt`. **Scans recognise all three** (in any letter case) in every language, so a rejected photo stays hidden whatever language it was rejected under.
- **A folder that already has a rejected folder keeps using it**, whatever its language: a rejection in a folder with `Odrzucone` goes there also under English. Only a folder without one gets a new folder in the current language. If a folder has several (e.g. created by the user), the one of the current language wins, else the first by name order. So switching the language never leaves two rejected folders side by side.
- **Existing folders are not renamed** on a language switch. This differs from the first idea (rename the folders Sito created), dropped because a rename on a settings change would touch the user's disk without a decision of theirs, can collide with sync clients and open Explorer windows, and needs every logged path rewritten; reusing the existing folder gives the same "one folder per photo folder" without moving anything. A user who wants the new name can rename the folder outside Sito: it is recognised under any of the three names, though „Cofnij” of a rejection whose folder was renamed reports the file as missing (as today).
- Core gets the names as a list (`REJECTED_DIR_NAMES`) and the folder to create as a parameter of the rejection, so `crates/core` stays without a notion of UI language; `src-tauri` maps the language to the name.
- Messages naming the folder („Folder „Odrzucone” jest skrótem…”, „…wybierz folder „Odrzucone”.”, the destination dropdown „folderu „Odrzucone””) name the current language's folder name.

### Installer and bundle

- **Windows installer:** English and German added next to Polish (NSIS picks the language of the system; no selector). Tauri's NSIS template ships English and German strings; check whether they cover our custom template's strings (`installer.nsi`), and add `English.nsh` / `German.nsh` like `Polish.nsh` where needed.
- **macOS:** the bundle lists its localizations (`CFBundleLocalizations`: pl, en, de), so macOS shows the app's own menu items (Hide, Quit, …) in the language and offers Sito in System Settings → Language & Region → Applications. Check on the Mac whether Tauri's default menu items follow it; if not, note it for [slice 23](23-macos-polish.md).
- The bundle's short and long description (`tauri.conf.json`) become English (they are not translated per language).

### Out of scope

- The release notes in „Co nowego?” stay English (they come from `CHANGELOG.md`, which is English); [slice 54](54-release-notes-markdown.md) formats them.
- The app's new name is [slice 53](53-rename-photosieve.md)'s: one English name, PhotoSieve, for every language (decided on 2026-11-22; the per-language names FotoSito and FotoSieb were dropped). This slice keeps the name in the translation files (`app.title`, the same value in all three), so slice 53 only changes that value.
- More languages: adding one is a new JSON file, a menu table entry and a rejected folder name.

## Plan

One commit per step, each with its tests and checks green.

1. **`feat`: the language setting.** `crates/core`: a `settings` module (migration adding `settings(key TEXT PRIMARY KEY, value TEXT NOT NULL)`, get/set, tests). `src-tauri`: `Language` enum (Polish, English, German) with the system language (`sys-locale`, license check, `notices:rust`, `cargo audit`) and the user's choice (`LanguageChoice`: system or a language); commands `get_language` (the effective language, the locale for formats and the choice) and `set_language`; the `language-changed` event to every window. Unit tests for mapping system locales (`pl-PL`, `en-US`, `de-AT`, `fr-FR` → English, empty) and choices.
2. **`refactor`: formatters per locale.** The four `pl-PL` formatters move into one i18n module that builds them per locale; tests in `pl-PL`, `en-GB`, `en-US` and `de-DE`.
3. **`feat`: English and German translations.** `en.json`, `de.json`; the i18n data layer (`ui/src/i18n/api.ts`) loads the language at start (before the first render, so nothing flashes in Polish) and follows `language-changed`; `<html lang>`. The key-completeness test; tests and the mocked Playwright suite stay in Polish, plus one mocked e2e test per language that walks the main screens with missing keys failing.
4. **`feat`: the language menu.** Menu label tables per language in `src-tauri`, „Ustawienia → Język” (radio items, the current choice checked), the menu rebuilt on a switch; test that every label exists in each language.
5. **`feat`: rejected folder per language.** `REJECTED_DIR_NAMES` in the scan and the cached timeline; the rejection takes the name to create and reuses an existing rejected folder (tests: none, one of each name, several, letter case, a symbolic link among them, undo in a reused folder, a nested folder). Messages name the folder of the current language.
6. **`build`: installer and bundle languages.** NSIS English and German, `CFBundleLocalizations`, English bundle descriptions.
7. **`docs`:** a new domain file `docs/domain/languages.md` (languages, the choice, formats, the rejected folder names), linked from the index and from [Rejecting](../domain/rejecting.md).

## Testing

- Unit and mocked e2e tests as above, also in this cloud container.
- In the real app (the user's machine): each language from the system setting and from the menu, switching with the viewer open, the bar at 900 px and the viewer at 824 px in German, plurals (0, 1, 2, 5, 22, 25 photos) and dates in each language, rejecting and undoing across a switch (a folder with `Odrzucone`, a folder without any, a folder with both `Odrzucone` and `Rejected`), the installer on an English or German Windows if available, the macOS app menu.

## Decisions of the review (2026-11-20)

- The language is chosen in the „Ustawienia → Język” menu until slice 15's settings screen exists.
- An existing rejected folder is reused, whatever its language; nothing is renamed on a switch.
- English chosen on a non-English system formats dates and numbers as `en-GB`.

## Progress

- Step 1 (the language setting): done. Migration 7 adds the `settings` table (`crates/core/src/settings.rs`); `src-tauri/src/language.rs` holds `Language`, `LanguageChoice`, the locale rules (`language/locale.rs`) and the `get_language` / `set_language` commands with the `language-changed` event. Not used by the UI yet (step 3).
- Step 2 (formatters per locale): done. `ui/src/i18n/formats.ts` builds the formats of a locale once (`formatsFor`, `useFormats` for the current language); the timeline day, the viewer's facts, the zoom badge and the update notice use it.
- Step 3 (English and German translations): done. `en.json` and `de.json`; `ui/src/i18n/api.ts` reads the language (`get_language`) and follows `language-changed`; `ui/src/i18n/language.ts` applies it before the first render (i18next's language is the locale, e.g. `de-AT`, so plurals and numbers follow it; `<html lang>` too). `translations.test.ts` checks keys, plural forms, placeholders and quotation marks; a missing key fails unit tests and is logged (`missing translation: …`), which `e2e/languages.spec.ts` turns into a failure while walking both windows in English and German. The bar at 900 px and the viewer bar around 824 px are checked in both languages: German „Nicht annehmen” did not leave the viewer info 300 px at 825 px and became „Zurücknehmen”. The English texts name the Windows Recycle Bin, like the Polish ones name Windows; per-platform names are [slice 23](23-macos-polish.md)'s. Until step 5 the rejected folder is still created as `Odrzucone` whatever the language.
- Step 4 (the language menu): done. `src-tauri/src/menu.rs` (renamed from `about.rs`) builds „Ustawienia → Język” with „Język systemu”, „Polski”, „English”, „Deutsch” as check items (the current choice checked) before „Pomoc” on Windows, and in the app menu after „About” on macOS; labels per language in `menu/labels.rs`. Every switch (menu or `set_language`) rebuilds the menu. The macOS branch could not be compiled in the cloud container (no macOS SDK); CI checks it.
- Step 5 (rejected folder per language): done. `RejectedDirName` in `crates/core/src/scan.rs` (`Odrzucone`, `Rejected`, `Abgelehnt`); scans and the cached timeline recognise all three in any letter case. `reject::prepare` takes the name of a new folder and reuses an existing rejected folder (the one of that name first, else the first by name; a link chosen this way is refused as before). The folder is found by its exact names, so on Linux a folder in another letter case is not reused (Windows and macOS find it in any case). `src-tauri` maps the language to the name (`Language::rejected_dir`). Messages name the folder of the current language through the translations. Pushed together with a fix for the real-app e2e suite, which since step 3 started the app in the runners' English (`SITO_SYSTEM_LOCALE`, debug builds only); that fix's commit came first by mistake and does not build alone.
- Step 6 (installer and bundle languages): done. NSIS gets English, Polish and German (English first, so a system in another language gets English); Tauri's own English and German strings cover every string of our template (the same keys as `Polish.nsh`), so no own files were needed. `src-tauri/Info.plist` lists `CFBundleLocalizations` (pl, en, de). The bundle descriptions are English. The installer itself is built only by the Release workflow, so it is first checked on the next test build or release; the macOS default menu items are noted for [slice 23](23-macos-polish.md).
- Step 7 (docs): done. [Languages](../domain/languages.md), linked from the index, [Rejecting](../domain/rejecting.md) and [Photos](../domain/photos.md); CLAUDE.md's language rules cover the three translation files.

## Fixes from review

- German „Zaakceptuj” is „Akzeptieren“ (was „Annehmen“), with „akzeptiert“ in the badge, hint and toasts, at the user's request (2026-11-21). The viewer bar is now checked in English and German both before and after accepting; „Akzeptieren“ leaves the details 300 px at 825 px.

## Tested in the real app (2026-11-30)

By Claude on the user's Mac (debug bundle, macOS set to German, computer use): with „Język systemu” both windows, the menus („Einstellungen → Sprache”, „Nach Updates suchen…”), the update notice and „Was ist neu?” are German; switching to English and to Polish in the menu changes the main window and the open viewer at once (dates „Montag, 6. April 2015” / „Monday, 6 April 2015” / „poniedziałek, 6 kwietnia 2015”, numbers „34.296” / „34,296” / „34 296”, plurals „2 photos”, „5 zdjęć”, „1 seria”, „4 serie”); the choice survives a restart. Rejecting under English created `Rejected`; after switching to Polish and refreshing, the photo stayed hidden and the next rejection went into the same `Rejected` folder; „Cofnij” brought both back. Observations: the toast of that second rejection says „→ Odrzucone” although the file is in `Rejected` (the message names the current language's folder, as planned, but here it names the wrong folder); macOS's own menu items (About, Hide, Quit, File, Edit, View, Window, Help) stay English, as noted for [slice 23](23-macos-polish.md). Not tried: the installers, the bar at 900 px and the viewer at 824 px in German.

What this test noticed outside the slice is collected in [slice 64](64-cleanup-from-testing.md).
