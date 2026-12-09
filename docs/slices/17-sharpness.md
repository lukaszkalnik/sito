---
status: 🚧 in progress
---

# Slice 17 – Sharpness within series

Planned on 2026-11-21 as „Sharpness suggestion” (relative), turned into an absolute „Nieostre” mark on 2026-11-21/22 and revised on 2026-12-01. **Rewritten on 2026-12-04** after step 2 showed that an absolute blur mark does not work with this kind of measure (see [Why relative](#why-relative)): the slice now compares the photos **within each series**, to help reject the less sharp shots and pick the sharpest. The user approved the plan on 2026-12-04, with the three proposals [for the review](#for-the-review-claudes-proposals-2026-12-04); the [history](#history) keeps what steps 1 and 2 did. Step 2 is done (2026-12-04): drop threshold 1.35, the simple comparison, tie tolerance 1.05 ([History](#history)). Step 3 is done (2026-12-04): storage, queue, pass and its thread, fixtures ([History](#history)). Step 4 is done (2026-12-09): marks, command, UI and their tests ([History](#history)). **Next: step 5** (real-app spec, test in the real app on this Mac, domain files, [Order of work](#order-of-work)).

## Idea

Within a series of near-identical shots, Sito compares how sharp the photos are and marks:

- **„Najostrzejsze”** (en „Sharpest”, de „Am schärfsten“): the sharpest photo of the series, as a hint which one to keep;
- **„Mniej ostre”** (en „Less sharp”, de „Weniger scharf“): photos clearly less sharp than the sharpest one, as candidates to reject.

The app only marks; the user decides. A mark never moves or changes a file and is not a „best photo” suggestion: it speaks of sharpness only (exposure, faces and eyes come with slices 18 and 21).

### Why relative

On 74 Flickr photos and 75 of the user's own, marked by the user, the edge-width measure did not separate sharp from blurred photos on an absolute scale: whatever was tuned, sharp and blurred photos stayed mixed (2026-12-03/04). Its score depends on the scene as much as on focus: fog, water, skin, grain, scans and shallow depth of field look like blur; fine, contrasty texture looks sharp even slightly out of focus. This is known for hand-made no-reference blur measures on real photos; tools that judge single photos reliably use learned models.

Within a series the scene is the same, so the content no longer skews the result: the shot with narrower edges really is the sharper one. That is what Sito needs to pick within a series. Absolute detection of out-of-focus single photos moves to [slice 44](44-out-of-focus.md), with a learned model.

## Behaviour

- **Which photos:** the photos of **series at the current gap** that are not rejected. Single photos are not measured: there is nothing to compare them with. A larger gap or an edit that makes new series measures their photos then; the measured values are kept, so going back costs nothing.
- **The measure** gives each photo its **edge width** in pixels at 2000 px on the long edge: how wide its sharpest edges are (see [Measure](#measure)); smaller is sharper. Photos it cannot judge (almost no edges, a RAW preview below 1024 px, an unreadable file) get no mark and do not count.
- **Relative value:** each judged photo's width divided by the narrowest width in its series (1.0 for the sharpest photo).
- **Marks**, only in series with at least two judged photos:
  - „Mniej ostre” on every photo whose relative value is at least the **drop threshold** (a setting, `sharpness_drop`, **default 1.35**, meaning 35 % wider edges; chosen by the user in [step 2](#order-of-work));
  - „Najostrzejsze” on the sharpest photo, **only when the series has at least one „Mniej ostre” photo**. A series whose photos are all about equally sharp gets no marks at all, so marks only appear where they help. Photos within a **tie tolerance** of the sharpest (**1.05**, fixed in code) all get „Najostrzejsze”;
  - photos in between get no mark.
- **Where the marks show:**
  - in the viewer bar, line 1 after the format badge, as a badge with a tooltip („Najostrzejsze zdjęcie tej serii” / „Wyraźnie mniej ostre niż najostrzejsze zdjęcie serii”, and their en/de texts);
  - on the strip thumbnails and on the grid tiles of series photos, as a small icon in the top-right corner (the accepted check stays bottom right), with the same tooltips and an `aria-label`;
  - the number is not shown; the dev tool prints it.
- **What counts:** only photos shown in the series. Rejected, trashed and gone photos never count, so rejecting the sharpest photo makes the next one the sharpest, and „Cofnij” brings the marks back. Marks follow edits (also in the viewer), „Cofnij” of rejections and edits, the gap and refreshes, since they are worked out from the current series and the cached widths. Accepted photos count like any other.
- **Background analysis:** after a folder's scan (and after the EXIF pass of a first Takeout scan), Sito measures the photos of series not measured yet, **newest series first**. The pill at the bottom centre shows „Ocena ostrości: 1234 z 8000.” (en „Rating sharpness: 1,234 of 8,000.”, de „Schärfe wird bewertet: 1.234 von 8.000.“) about once a second, counting the series photos at the current gap including those measured before. Marks appear as they are computed, refreshed at most every 2 s.
- **The viewer's series first:** when the viewer shows a series not measured yet, it is measured next.
- **Staying out of the way:** as planned before: the pass starts once scan, refresh and EXIF pass are done, stops when another folder is opened, stops for a move or emptying of the cache ([Cache](../domain/cache.md)) and goes on afterwards, and waits while thumbnails are waiting to be rendered. One or two threads, decided in step 2 from the timing.
- **„Wyczyść dane zdjęć”** empties the widths with the rest of `photos.db`.

## Measure

Built in step 1 and tuned in step 2 (`crates/core/src/analysis/`): decode downscaled to 2000 px on the long edge, grayscale; a slight blur (σ 0.7) against noise; edges within 4 % of the sides ignored; edge pixels from Sobel gradients with at least 35 levels of contrast; each edge's width between 10 % and 90 % of its rise, corrected for its angle; faint edges' widths divided by 1.4; tiles of 128 px with at least 128 edges; per tile and axis the width that 5 % of its edges stay below, the worse axis counting.

What changes for the relative use:

- **A continuous width instead of the 0–100 score.** The score was clamped (full up to 1.5 px, none from 4 px), so many sharp photos tied at 100 and could not be told apart. The photo's value becomes the **mean tile width of its 10 % narrowest tiles** (at least 4 judged tiles), in hundredths of a pixel, unclamped: `fn edge_width(image: &GrayImage) -> Option<EdgeWidth>` (`EdgeWidth` a newtype over `u16`). The `Sharpness` score and its constants `SHARP_WIDTH`, `BLURRED_WIDTH` go.
- **The simple comparison** (each photo's own narrowest tiles) stays: the user found it works well on the sample (step 2), so comparing tiles at the same place, which would mean storing numbers per tile, is not built.

### Known limits

- **Different framing within a series** (zoom, a subject walking into the frame, a turned camera): the photos' best tiles show different things, so the comparison is weaker. A series of really different shots can get wrong marks.
- **Focus on the background** (back-focus): a shot whose background is sharp and subject soft can still come out sharpest. Faces ([slice 21](21-faces-and-eyes.md)) fix that later.
- **Noise:** a shot at a much higher ISO than its neighbours gets narrow fake edges; the smoothing damps it.
- **Intentional blur** (one panned shot among static ones) is marked „Mniej ostre”; the user simply keeps it.

## Storage

- Widths are **derived data** in the photo cache (`photos.db`), table `analysis (name TEXT, size INTEGER, mtime_ns INTEGER, edge_width INTEGER, PRIMARY KEY (name, size, mtime_ns))`, keyed by **file identity** (name, size, modification time; [Photos](../domain/photos.md#moved-and-renamed-photos)), so moved and renamed photos keep their value and a changed file is measured again. `edge_width` is `NULL` for a photo measured that cannot be judged. Photos without a modification time are measured but not stored.
- The meta table gets `analysis_version`: a change of the measure empties only `analysis`.
- **Cleaning:** after a complete scan, rows no cached photo matches are removed; `PhotoCache::clear` empties `analysis` too.
- The drop threshold is a setting in the action log's settings (key `sharpness_drop`, in percent of extra width, the default when missing or invalid). No field in the UI in this slice.

## Code

Package by feature: `analysis` (the measure, store, queue and pass, shared later with slices 18 and 45) and `focus` (this slice's marks).

- `crates/core/src/analysis.rs` + `analysis/`: `prepare.rs`, `edges.rs`, `tiles.rs` (built), `sharpness.rs` (`edge_width`), `store.rs` (the table), `queue.rs` (pure: photos of series not rejected and not measured, newest series first, a priority series first, changes by gap, edits, refreshes and undo), `pass.rs` (batches of 50, measure, store, progress and stop check injected, no threads).
- `crates/core/src/focus.rs`: `fn focus_marks(grouping: &Grouping, widths: &Widths, settings: FocusSettings) -> FocusMarks`, pure: per photo `Sharpest` or `LessSharp`, nothing for the rest.
- **Tuning tools:** the `sharpness` example prints each photo's width, series and relative value; `scripts/sharpness_report.py --series` writes the series page ([Choosing the threshold](#choosing-the-threshold)). `scripts/flickr_sample.py`, the report's Flickr credits and the tuning copies outside the repo (Flickr sample, own photos, marks) were removed on 2026-12-04; only `~/sito-tuning/timing-2016.{jsonl,log}` stays, as the timing baseline.
- `src-tauri/src/analysis.rs` (+ `analysis/`): the pass thread (woken by scan, refresh and EXIF pass done, a gap change or edit, a restored photo, a priority asked, the cache back after a move; stopping on a new `Generation`, a scan no longer current and `CacheGate::is_closing`; a gate share per batch); waiting for idle thumbnail workers; events `analysis-progress` (1 s) and `focus-marks-changed` (at most every 2 s, and when the pass ends); commands `get_focus_marks(scanId, maxGapSeconds)` → `{ sharpest: id[], lessSharp: id[] }` and `prioritize_analysis(id)` (the viewer's series first); the gap reaches the pass through the existing timeline commands.
- UI: `ui/src/features/focus/` (`api.ts`, `useFocusMarks(scanId, gap)` like `useAcceptedIds`, reloaded on `focus-marks-changed` and timeline changes; `FocusBadge` for the viewer bar, `FocusMark` for grid and strip thumbnails); the pill note in `ScanNotes`; strings in `pl.json`, `en.json`, `de.json`.
- `docs/domain/sharpness.md` (what is measured, the marks, the pass, known limits), linked from the index; `timeline.md` and `cache.md` point to it.

## Choosing the threshold

The user chooses the drop threshold by looking at real series, not numbers.

- **The sample:** series from the user's own folders (copies in `~/sito-tuning/series/`, outside the repo; the originals are only read): about 40 series at the default gap, half picked for the largest spread of widths, half at random, from different years and cameras.
- **The page** (`sharpness_report.py --series <folder>`, served on `127.0.0.1` and opened in the browser pane, never published): one row per series, its photos in time order, each tile showing its relative value; a **slider** for the drop threshold marks the tiles „Najostrzejsze” / „Mniej ostre” as it moves. A click opens a photo at 100 %; ←/→ step **within the series and keep the scroll position**, so the same spot of each shot is compared.
- **Marking:** the user marks photos that look clearly less sharp than the best of their series (B) and those that do not (S); the page counts the slider's mistakes, shows the threshold with the fewest, and „Kopiuj wynik” copies the result to paste into the chat. Marks stay in the page's local storage.
- With the marks Claude checks the simple against the aligned comparison and the tie tolerance, and the default threshold is set from the final run.

## Order of work

1. **Measure and tuning tools** — done ([History](#history)).
2. **Relative measure and tuning with the user** — done ([History](#history)): `edge_width`, the example's relative values, the series page and its tests; the series sample; the user marks and names the threshold. Timing on the 34,000-photo folder: how many photos are in series and how long they take; with more than about an hour, two threads or a smaller size.
3. **Storage and pass** (core and Tauri) with their tests, and the fixtures `fixtures/sharpness/` with their integration test — done ([History](#history)).
4. **Marks and UI**, mocked e2e tests — done ([History](#history)).
5. **Real-app spec, test in the real app on this Mac**, domain files, slice done.

## Tests

Cases, listed before writing them:

- **Measure (unit, synthetic):** width grows strictly with Gaussian σ (0 to 4) and with motion blur; the same scene at two contrasts gives about the same width; a sharp subject on a blurred background gives the subject's width; a uniform image and too few edges give none; rotation by 90° the same; tiny, 1×1, 0×0, panoramas; a preview below 1024 px `PreviewTooSmall`; noise on a blurred image does not make it narrow.
- **Marks (unit):** series of 0, 1, 2 and many photos; the sharpest first, in the middle, last; values just below and at the threshold; ties within the tolerance (two „Najostrzejsze”); all photos alike (no marks); unjudged photos mixed in, one judged photo only (no marks), none judged; single photos never marked, also pinned single by an edit; rejecting the sharpest photo (the next becomes sharpest) and undoing it; accepted photos; manual series; a photo in a series at one gap and single at another (marked only in the series).
- **Store (unit):** store and read back; changed size or mtime hides a row; the same identity at another path finds its value; a new `analysis_version` empties only `analysis`; `NULL` rows count as measured; cleaning; `clear`; non-ASCII names.
- **Queue and pass (unit):** only photos of series, newest series first; a larger gap or an edit queues the new series members, a smaller one measures nothing; refreshes and undo add photos, rejections drop them; resumes without measuring again; the priority series first, also mid-batch; stops within a batch; progress counts include photos measured before.
- **Real photos (integration, `fixtures/sharpness/`):** a few freely licensed photos (scikit-image samples, a Wikimedia burst), each as a series with copies blurred by known amounts (σ 0.5, 1, 2, 4; motion blur) and a noisy copy, made by a script in `scripts/`; the full pipeline marks the original „Najostrzejsze”, the σ ≥ 2 and motion copies „Mniej ostre”, and a series of only σ 0.5 copies and the original nothing. Sources and licenses in `fixtures/README.md`; a few MB in all.
- **Tauri (unit):** `get_focus_marks` for a scan not current is empty; marks for another gap come from cached widths.
- **Tuning tools:** the series page's logic (`node --test`): marks per threshold, ties, mistakes, the best threshold, the copied result; the report script on a tiny folder.
- **UI (Vitest):** the viewer badge for both marks, none for unmarked or unjudged photos and single photos; the icons on grid tiles and strip thumbnails with their labels, next to the accepted check; marks of an old scan never shown; the pill note in all three languages.
- **Mocked e2e (Playwright):** marks arrive while the grid is shown; rejecting the sharpest photo moves „Najostrzejsze”, „Cofnij” restores it; taking a photo out of a series („Wyjmij z serii”) removes its mark and updates the rest; a larger gap marks its new series.
- **Real app (`e2e-app/`, one spec):** a gallery from `fixtures/sharpness/`; after the pass the marks are as in the integration test; reject the sharpest photo, undo.

## Testing on this Mac

Unit, mocked e2e and the real-app spec run here; in the real app (debug bundle, computer use) on the user's folders: the pass on the 34,000-photo folder (time, a smooth grid, the pill, resuming), marks in grid and viewer, rejecting and undoing, an edit in the viewer, changing the gap, a refresh, opening another folder during the pass. Every test edit is taken back, gap and view restored. Not testable here: the Windows machine (time and smoothness there); the slice stays 🧪 for that part.

## Decisions

Answered by the user on 2026-11-22 and 2026-12-01 (the ones still in force): the number is not shown, only marks; measured at 2000 px; the marks are part of this slice; the threshold is chosen by the user on a page with a slider; no threshold field in the „Pamięć podręczna” dialog.

Decided by the user on 2026-12-03 and 2026-12-04:

- **„Nieostre” would have meant that nothing in the photo is sharp** (2026-12-03); the absolute mark was then dropped (2026-12-04).
- **Relative scoring within a series** (2026-12-04), meant to help reject the less sharp shots or pick the sharpest. This replaces the absolute „Nieostre” mark, the all-blurry series mark and the marks on single photos (decisions of 2026-12-01), and partly reverses „no star” (2026-11-22): the sharpest photo is marked, as a hint about sharpness, not as the best photo.

### For the review (Claude's proposals, 2026-12-04)

Approved by the user on 2026-12-04 with the plan:

1. Marks only in series with a clear difference (no „Najostrzejsze” when all shots are alike).
2. Marks on grid tiles too, not only in the viewer, so the less sharp shots can be rejected from the grid.
3. Single photos are not measured, which also saves time.

## Related

- [Slice 44](44-out-of-focus.md): absolute out-of-focus marks on single photos, now with a learned model (its approach 3); it can reuse the analysis pass, store and the mark icons.
- [Slice 18](18-exposure-weights.md): the relative sharpness becomes one input of a weighted best-photo suggestion.
- [Slice 21](21-faces-and-eyes.md): faces tell where the subject is, the fix for back-focus.
- [Slice 16](16-show-rejected.md): rejected photos shown in a series do not count.
- [Slice 63](63-series-of-one.md): a series of one has nothing to compare and gets no marks.
- [Slice 15](15-settings.md): the widths live in `photos.db` and are emptied with „Wyczyść dane zdjęć”; the pass respects the cache gate.

## History

- **Step 1 (2026-12-01):** the measure in `crates/core/src/analysis/` with unit tests on synthetic images, the `sharpness` example, `flickr_sample.py` (never run against the API), `sharpness_report.py` and its page in `scripts/sharpness_report/` (tests: `node --test scripts/sharpness_report/`, `uv run --with pillow python -m unittest discover -s scripts -p "test_*.py"`).
- **Step 2, absolute threshold (2026-12-02 to 12-04):** 74 Flickr photos (their license and EXIF were checked by a script fetching pages in the user's signed-in Chrome instead of opening each page; not to be repeated), marked by the user: 45 sharp, 29 blurry. Tuning raised the leave-one-out result from 24 to 17 mistakes of 71 (the last version, narrowest edges per tile: at 50 it caught 11 of 26 blurry photos and marked none of 45 sharp ones), all tuned and tested on the same photos. On 75 of the user's own photos the user still saw sharp and blurred ones mixed, which ended the absolute approach (see [Why relative](#why-relative)).
- **Step 2, relative measure (2026-12-04):** `edge_width` (`EdgeWidth`, hundredths of a pixel, mean of the 10 % narrowest tiles, unclamped) replaced the 0–100 score; the `sharpness` example measures only series photos at the default gap and prints each photo's width, series and relative value; `sharpness_report.py --series <folder>` writes the series page (tests: `node --test scripts/sharpness_report/`, `uv run --with pillow python -m unittest discover -s scripts -p "test_*.py"`), checked in the browser pane on synthetic series.
- **Step 2, timing and sample (2026-12-04):** on the whole „Zdjęcia Google” folder on the external SSD (M1, one thread, release build): 34,140 photos, **10,550 in series (31 %) at the default gap** in 3,595 series (2,585 of two photos); scan 70 s, measuring 30.5 min (173 ms per photo: 111 decode, 63 measure); 83 photos not judged (73 too small, 9 without edges, 1 unreadable). Under the one-hour limit, so **one thread** at 2000 px stays. Output kept in `~/sito-tuning/series-all.{jsonl,log}`. The sample: 40 series, 144 photos, 2007–2019, six cameras (20 with the largest spread, at most three per year; 20 at random, seed 17; JPEG only, at most 15 photos), copied with their Takeout date files to `~/sito-tuning/series/01`–`40` (originals only read); the copy groups into the same 40 series. Page served with `python3 -m http.server --bind 127.0.0.1 --directory ~/sito-tuning/series 8017`, at `http://127.0.0.1:8017/report.html`.
- **Step 2, threshold (2026-12-04):** the user looked through the sample on the page without marking photos: „it works really well”, and the clearly blurred photos sit above 1.3–1.4. Default drop threshold **1.35** (the middle). On the whole folder it marks 1,302 photos „Mniej ostre” in 416 of 3,567 comparable series (1.3: 1,494 in 498; 1.4: 1,130 in 356); 92 of the marked series get two „Najostrzejsze” at the tie tolerance 1.05, kept as planned. Without the user's marks there was nothing to tune the aligned comparison or the tie tolerance against, and the user was satisfied with the simple one, so the simple one stays.
- **Step 3, storage and pass (2026-12-04):** built as planned, with these details:
  - **Core:** `analysis/measurement.rs` (`Measurement::{Judged, Unjudged}`; `measure(path)` gives `Unjudged` for too small, edgeless or undecodable photos and the error `Unreadable` for a file that cannot be read now, which is not stored, since it may be readable later), `analysis/store.rs` (the `analysis` table as planned, as methods of `PhotoCache`: `measurements`, `store_measurements`, `clean_measurements`; `clear` empties it; a new `CACHE_VERSION` keeps it, a new `ANALYSIS_VERSION` empties only it), `analysis/queue.rs` (`SeriesPhotos`: the series that still **show at least two photos**, so a series left with one photo after rejections is not measured until an undo brings a second back; `pending` puts the priority series first), `analysis/pass.rs` (`Pass::run_batch` / `run` over a `PassHost`; the pass keeps in memory what it measured but could not store: photos without a modification time, unreadable files, a failed store, so they are not measured again while the folder stays open). A **replan** (any wake-up) ends the batch after the current photo, so a priority or a new gap takes effect within one photo.
  - **Tauri:** `src-tauri/src/analysis.rs` (`AnalysisState`: the ready folder, gap, priority and a change flag behind one lock with a condvar; `ready`, `wake`, `set_gap`, the command `prioritize_analysis(id)`), `analysis/host.rs` (the `PassHost`: snapshot from the scan's cached series at the gap last asked by `get_series`; stop on another scan, a new generation or `CacheGate::is_closing`; replan on a wake-up; waits in steps of 100 ms while the thumbnail pool is busy, `WorkerPool::is_idle`; events `analysis-progress` `{ scanId, done, total }`, the first at once, then at most every second and at the end, and `focus-marks-changed` with the scan id, at most every 2 s and when the pass ends), `analysis/thread.rs` (the thread, a gate share per batch, cleaning the table when a folder becomes ready). Wake-ups: the end of the EXIF pass (`completion.rs`, also when nothing was pending, so also after a refresh and after a cache move) calls `ready`; `get_series` sets the gap; `edit_series` and `undo` wake; `clear_photo_data` wakes after emptying (also when refused as busy, since the pass may have stopped for it). Rejecting does not wake: the next batch drops the photo anyway.
  - **Fixtures:** `fixtures/sharpness/` (2.8 MB, 17 photos): three series from scikit-image samples (astronaut, coffee, rocket; public domain and CC0), made by `scripts/make-sharpness-fixtures.py`; no Wikimedia burst was needed. Relative widths: σ 2, σ 4 and motion 1.76–4.26, σ 1 1.18–1.26, σ 0.5 1.04–1.10, the rocket series at most 1.08, and the **noisy copies tie with the original** (1.00), so in step 4 they also get „Najostrzejsze”. `crates/core/tests/sharpness.rs` checks this through the store and the pass; step 4 adds the marks to it.
  - Not done here (step 4): `get_focus_marks`, `focus.rs`, the `sharpness_drop` setting, UI. Not yet run in the real app (steps 4 and 5).
- **Timing so far (external SSD, M1):** 5,201 photos of 2016 in 19.5 min on one thread (222 ms each, 152 decode, 70 measure); with the later measure about 163 ms on a small warm folder, two threads about twice as fast. Measuring only series photos cuts this by their share, measured in step 2.
- **Step 4, marks and UI (2026-12-09):** built as planned, with these details:
  - **Core:** `crates/core/src/focus.rs`: `focus_marks(grouping, widths, settings)` with `Widths` (judged widths by position of the photos left) and `FocusMarks` (marks by position); compared in whole numbers (hundredths of a pixel × 100 against the narrowest × 105 or × (100 + drop)), so a value right at a threshold is never off by rounding; the tie is checked first. `FocusSettings::from_setting` reads `sharpness_drop` as a whole number of percent from 1 to 1000 (`DROP_SETTING`, default 35), anything else gives the default. The fixtures' integration test now checks the marks: original and noisy copy „Najostrzejsze”, σ 2, σ 4 and motion „Mniej ostre”, the rocket series nothing; **the σ 0.5 copy of the astronaut (1.04) ties too** and gets „Najostrzejsze”, which the test allows.
  - **Tauri:** `src-tauri/src/focus.rs`, the command **`get_focus_marks(scanId, maxGapSeconds)`**: it takes the scan id (not planned), so a window of a scan no longer shown gets no marks (the test „a scan not current is empty”). It reads the series of the cached grouping at the gap, the widths from `photos.db` outside the scan's lock, and the widths the pass could not store (`AnalysisState::set_unstored`, published by the pass thread after every batch), and maps positions to ids if the timeline is still at the same revision (else tries again, up to three times).
  - **UI:** `ui/src/features/focus/`: `api.ts` (`getFocusMarks` → a `Map` of id to `'sharpest' | 'lessSharp'`, checked; `prioritizeAnalysis`; the two events), `useFocusMarks(scanId, gap)` (reloaded on `focus-marks-changed` of its scan and on `timeline-changed`, which also covers edits and refreshes), `useAnalysisProgress(scanId)` (the pill's count while photos are left), `FocusBadge` (viewer bar, line 1 after the format badge), `FocusMarkIcon` (top right among the tile's badges, top right on strip thumbnails; blue focus frame with a dot for „Najostrzejsze”, amber with a dashed dot for „Mniej ostre”). Strip thumbnails name their marks („IMG_1.jpg (zaakceptowane, najostrzejsze)”). The viewer calls `prioritize_analysis` for every photo it shows. German groups four-digit numbers too, so the pill reads „1.234 von 8.000“.
  - **Tests:** unit tests in `focus.rs` (sizes, positions, thresholds, ties, unjudged, singles, rejecting and undo, gap, taking out, manual series, the setting) and `src-tauri/src/focus.rs`; Vitest for the hook, progress, parsing, tile, viewer badge and strip, the pill in three languages and the viewer's priority call; mocked e2e `ui/e2e/focus.spec.ts` (the mocked backend marks series from given widths like core, option `focus`).
  - Not done here (step 5): the real-app spec, the test in the real app on this Mac, the domain files (`docs/domain/sharpness.md`).
