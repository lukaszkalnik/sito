---
status: 📝 planned
---

# Slice 17 – Blurry photos in series

Planned on 2026-11-21 in a cloud session (Linux container, no access to the user's galleries) as „Sharpness suggestion”; revised after the user's corrections (an absolute measure instead of a relative one, 2026-11-21) and answers (2026-11-22, [Decisions](#decisions)). On 2026-11-22 the user dropped the star on the sharpest photo, so the slice no longer suggests a photo and was renamed. **Revised on 2026-12-01 on the user's Mac** against the code as it is after slices 14, 15, 22, 38, 59, 62 and 64 (cache gate, edits, three languages); what changed is listed in [Changes in the 2026-12-01 revision](#changes-in-the-2026-12-01-revision), and the points still open are in [To confirm in the review](#to-confirm-in-the-review).

## Idea

Sito measures how sharp each photo of a series is, with a score that means the same in every series, and marks the photos that look blurred as „Nieostre”. A series where no photo is sharp is marked too, so the user sees at once that it has no usable shot. The score itself is not shown.

- The app only marks; the user decides. A mark never moves or changes a file, and no photo is suggested as the best one (dropped by the user; see [Decisions](#decisions)).
- A relative score (the sharpest photo of a series = 100 %) was dropped too: it cannot say that every shot of a series missed focus. The absolute score can, and stays comparable between series.
- This builds the core of [slice 44](44-out-of-focus.md) (an absolute measure and the „Nieostre” mark), limited to photos in series; slice 44 then adds single photos, marks in the grid, dismissing and the „Nieostre” view (see [Related](#related)).

## Behaviour

- **Which photos:** only photos of series with at least two photos at the **current gap** are measured (automatic and manual series, [Grouping](../domain/grouping.md)). Single photos (also photos pinned single by an edit) are not measured in this slice, and series of one left after rejections are not either: a series of one has nothing to compare and its fate is open in [slice 63](63-series-of-one.md). Rejected photos count for "two or more" like they count for grouping, but are never measured themselves. A larger gap or an edit that forms new series measures their photos then (the viewer's series first).
- **The score** is a number from 0 to 100 (see [Measure](#measure)): roughly the share of the photo's sharpest edges that look sharp at the measured size. It is not shown in the app; it decides the marks, and the dev tool prints it. Photos the measure cannot judge (almost no edges: fog, a clear sky, a plain wall; a RAW file whose embedded preview is below 1024 px on its long edge; an unreadable file) get no mark.
- **„Nieostre” on a photo, in the viewer only:** a photo of a series scoring below the **blur threshold** (a setting, default tuned on the user's galleries in [step 2](#order-of-work), e.g. 40) shows a „Nieostre” badge (en „Blurry”, de „Unscharf“) in line 1 of the viewer bar, after the format badge, and a small mark in the top-right corner of its strip thumbnail (the accepted check stays bottom right), both with the tooltip „Zdjęcie wygląda na nieostre” (en „The photo looks blurry”, de „Das Foto wirkt unscharf“). Sharp photos and photos that cannot be judged get no mark. Grid tiles get no per-photo mark. A photo that is single at the current gap shows no mark even if it was measured at another gap, so what is marked never depends on the order the user changed the gap in.
- **„Nieostre” on a series, in the grid:** when every judged photo of a series is below the threshold (and at least one was judged), its header gets a „Nieostre” badge after its text (after the edited pencil, if any), tooltip „Żadne zdjęcie tej serii nie jest ostre” (en „No photo in this series is sharp”, de „Kein Foto dieser Serie ist scharf“). The viewer's strip of such a series shows its photos' marks, no series mark.
- **What counts for the series mark:** only photos shown in the series: rejected, trashed and gone photos never count, so rejecting the only sharp photo of a series marks the series, and „Cofnij” takes the mark off again. The marks follow edits (also in the viewer), „Cofnij” of rejections and edits, the gap and refreshes, since they are worked out from the current series and the cached scores. Accepted photos count like any other.
- **Background analysis.** After a folder's scan (and after the EXIF pass of a first Takeout scan, which can still change the series), Sito measures the photos in series of two or more at the current gap, newest first. The pill at the bottom centre ([Main window bar](../domain/timeline.md#main-window-bar)) shows „Ocena ostrości: 1234 z 20 000.” (en „Rating sharpness: 1,234 of 20,000.”, de „Schärfe wird bewertet: 1234 von 20.000.“), about once a second, counting the photos to measure at the current gap including those already measured, so a resumed pass goes on from where it stopped. Marks appear as they are computed, refreshed at most every 2 s.
- **The viewer's series first.** When the viewer shows a series whose photos are not all measured, those photos are measured next.
- **Staying out of the way:** the pass runs on one thread, starts only once the folder's scan, refresh and EXIF pass are done (and starts again after a refresh), stops when another folder is opened, stops for a move or emptying of the cache ([Cache](../domain/cache.md)) and goes on afterwards, and waits while thumbnails are waiting to be rendered.
- **„Wyczyść dane zdjęć”** empties the scores with the rest of `photos.db`; the next opening of a folder measures its series again. Its text in the dialog already says the folder is read again; it gains nothing.

## Measure

Pure functions in `crates/core` on a grayscale image, no I/O. An absolute measure looks at **how wide edges are**, not how much detail there is: a sharp edge goes from dark to light within 1–2 px at a given size, a blurred one over many, whatever the scene. The approach follows established no-reference blur metrics (edge width, Marziliano et al. 2002; just-noticeable blur and CPBD, Ferzli & Karam 2009, Narvekar & Karam 2011).

1. **Fixed size.** Decode downscaled (the reduced-size JPEG decode of `decode_photo`, RAW through its embedded preview, TIFF's first page) and resize to **2000 px on the long edge** (see [the change from 2048](#changes-in-the-2026-12-01-revision)), grayscale. At 1024 px a 12 MP phone photo is shrunk four times and a slight miss of focus disappears; about 2000 px keeps it visible (decided by the user). Photos smaller than that are measured at their own size, if their long edge is at least 1024 px.
2. **Edges.** Sobel gradients; edge pixels are the local maxima of the gradient magnitude above a contrast threshold. For each edge pixel, its **width** is the distance between the intensity minimum and maximum on either side along the gradient direction (rounded to horizontal or vertical).
3. **Per edge: sharp or not.** An edge counts as sharp when its width is at most the just-noticeable blur width for its contrast (wider for low-contrast edges, as in CPBD).
4. **Per tile:** tiles of 128×128 px; a tile with too few edge pixels is skipped. Tile score = share of its edges that are sharp.
5. **Photo score = mean tile score of the best 10 % of tiles with enough edges**, as 0–100. The subject is usually what is in focus, so a blurred background (bokeh) or a plain sky does not pull the score down. With too few judged tiles the photo has no score.

Motion blur widens edges in one direction only; it counts as blur here (the direction could tell it apart from defocus later, for slice 44's reason text).

The constants (contrast threshold, minimum edges per tile, best share, minimum tiles) are tuned in [step 2](#order-of-work) and then fixed in code; only the blur threshold is a setting. Every change of the measure after that bumps `ANALYSIS_VERSION`.

Considered and dropped: variance of the Laplacian (the first plan; depends on the scene's texture, so only comparable within a series), Tenengrad (the same weakness), a no-reference quality model via ONNX (slice 44's approach 3; a model download and a license to check, possibly later if this measure is not good enough).

### Known limits

- **Focus on the background instead of the subject** (back-focus): sharp background tiles score high, so a shot whose subject is soft but whose background is sharp is not marked. Telling the subject apart needs faces ([slice 21](21-faces-and-eyes.md)) or the camera's focus point from maker notes; until then this is a known limit, named in the domain file once the slice ships.
- **A very small subject** (far below 10 % of the photo) shares the best tiles with blurred ones and scores lower, so it may be marked although it is sharp.
- **Strong noise** (high ISO) adds fake narrow edges; the contrast threshold and the downscale damp it.
- **Intentional blur** (panning, long exposures) scores low and gets marked; the user simply keeps such a photo (dismissing a mark comes with slice 44).

## Storage

- Scores are **derived data** in the photo cache (`photos.db`), in a new table `analysis (name TEXT, size INTEGER, mtime_ns INTEGER, sharpness INTEGER, PRIMARY KEY (name, size, mtime_ns))`, keyed by the photo's **file identity** (file name, size, modification time; the identity scans use to recognise moved photos, [Photos](../domain/photos.md#moved-and-renamed-photos)) instead of its path. `sharpness` is `NULL` for a photo measured that cannot be judged. So a photo moved or renamed outside Sito, a renamed scanned folder or a photo restored by „Cofnij” under its old name keeps its score with no extra code, and a changed file (other size or mtime) is simply measured again. A copy shares the score, which is right: it is the same image. Photos without a modification time are measured but not stored. (A photo restored under a new name because its own was taken has another name and is measured again; that is rare.)
- The photos table and its `CACHE_VERSION` stay as they are. The meta table gets `analysis_version`: a change of the measure empties only `analysis`.
- **Cleaning:** after a complete scan, rows that no cached photo matches any more are removed (one `DELETE … WHERE NOT EXISTS`, with the photos' names matched in Rust where SQL cannot cut a path). `PhotoCache::clear` empties `analysis` too.
- The blur threshold is a setting in the action log's settings (key `blur_threshold`, a whole number 0–100, the default when missing or invalid). No field in the cache dialog ([To confirm](#to-confirm-in-the-review)).

## Code

Package by feature: `analysis` (shared by slices 17, 18, 44–46) and `blur` (this slice's marks).

- `crates/core/src/analysis.rs` + `analysis/`:
  - `prepare.rs`: decode and normalise to the grayscale image (`PreviewTooSmall` as an error variant), reusing `decode_photo` with `max_edge`; one decode for every measure, so slices 18/45 later run their histogram on the same pixels.
  - `edges.rs`: edge pixels and their widths; `sharpness.rs`: `fn sharpness(image: &GrayImage) -> Option<Sharpness>` (`Sharpness` a newtype over `u8`, 0–100, built through `TryFrom`); `tiles.rs`: the tile grid and the best-share selection, generic over a per-tile measure.
  - `store.rs`: the `analysis` table on `PhotoCache`'s connection (scores of a list of photos, store a batch, clean, version check); SQL stays in core's data layer.
  - `queue.rs`: the order of work as pure logic (photos in series of two or more at a gap, minus rejected photos and those measured, newest first, a priority set that goes first, re-planned when the series or the gap change); `pass.rs`: runs the queue in batches of 50 with a measure function, a store function, progress and a stop check, all injected, no threads (the caller drives it).
- `crates/core/src/blur.rs`: `fn blur_marks(grouping: &Grouping, scores: &Scores, threshold: BlurThreshold) -> BlurMarks`, pure: the blurry photos (positions), and per series `SeriesFocus { HasSharp, AllBlurry, NotJudged }`; series of one are `NotJudged`.
- `crates/core/examples/sharpness.rs`: the dev tool, `cargo run --release -p sito-core --example sharpness -- <folder> [gap] [threshold]`, prints every series of a folder with each photo's score, its marks and the time per photo, without the app and without touching the cache. Used to tune the measure in [step 2](#order-of-work).
- `src-tauri/src/analysis.rs` (+ `analysis/`):
  - the pass thread: one long-lived thread woken by a condition variable (scan done, refresh done, EXIF pass done, gap changed, series edited, priority asked, cache back after a move), stopping on a new `Generation`, on a scan that is no longer current, and on `CacheGate::is_closing`; holds a gate share per batch, never across waiting;
  - waiting for thumbnails: the thumbnail worker pool gets a count of queued and running jobs and a way to wait until it is idle, which the pass checks before each photo;
  - **the gap:** the backend does not know the main window's gap today (it is per folder in the UI's storage and only passed with `get_series`), so the main window sends it with a new command `set_analysis_gap(seconds)` whenever its gap is set (also on opening a folder); the pass measures at that gap;
  - events `analysis-progress` (throttled to 1 s with `throttle.rs`) and `blur-marks-changed` (at most every 2 s, and when the pass ends); commands `get_blur_marks(maxGapSeconds)` → `{ blurryPhotos: id[], blurrySeries: id[] }` (a series named by the id of its newest photo shown) and `prioritize_analysis(id)` (the viewer's shown photo; its series goes first).
- UI: `ui/src/features/blur/` (`api.ts`, `useBlurMarks(scanId, gap)` holding the marks like `useAcceptedIds`, reloaded on `blur-marks-changed` and timeline changes; `BlurBadge` for the viewer bar and the series header, `BlurMark` for the strip thumbnail, in the viewer's dark colours there); the pill note in `ScanNotes`; strings in `pl.json`, `en.json`, `de.json` (plural-free: the counts are numbers in a sentence, formatted per locale).
- `docs/domain/`: a new topic `sharpness.md` (what is measured, the marks, the pass, known limits), linked from the index; `timeline.md` (pill, viewer bar, strip, series header) and `cache.md` (the scores in `photos.db`) point to it.

## Order of work

1. **Measure and dev tool** (core only): `prepare`, `edges`, `tiles`, `sharpness`, their unit tests on synthetic images, the fixture sets, and the dev tool.
2. **Tune on the user's galleries, with the user** (a stop for review): run the dev tool on this Mac on the user's folders (the 34,000-photo folder on the external SSD and a few event folders the user names), send the user a list of series with scores and the photos at the edge of the threshold, and agree on the default threshold and the constants. Also measure the time per photo; if the pass of the 34,000-photo folder would take more than about 30 minutes, the plan is revised before going on (e.g. two threads, or a smaller size).
3. **Storage and pass** (core and Tauri), with their tests.
4. **Marks and UI**, mocked e2e tests.
5. **Real-app spec, test in the real app on this Mac** (debug bundle, computer use), domain files, slice done.

## Tests

Cases, listed before writing them:

- **Measure (unit, synthetic images):** a step edge blurred with growing Gaussian σ gives growing widths and falling scores (strictly); a sharp pattern scores near 100, the same pattern at σ 2 and 4 well below; the score of a sharp image barely changes with its contrast and texture (a checkerboard, sparse lines, a low-contrast pattern), unlike a Laplacian variance; a sharp subject on a blurred background scores like the subject alone; a blurred subject on a sharp background (back-focus) is recorded as a known limit; motion blur lowers it; a uniform image and too few edges give no score; rotation by 90° gives the same score; images smaller than a tile, 1×1, 0×0, very wide panoramas; a preview below 1024 px gives `PreviewTooSmall`; added noise on a blurred image does not make it score as sharp.
- **Real photos (integration, `fixtures/sharpness/`):** real photos with a known source and a free license (scikit-image sample photos, CC0 / public domain; real bursts from Wikimedia Commons, e.g. „Kautex Baustelle 2016-08-25 – 01…11”, CC BY-SA 4.0), scaled to about 2400 px, each with copies blurred by known amounts (defocus σ 1, 2, 4; motion blur) and with noise; each set is one series by EXIF time. Made by a script in `scripts/` like the other fixtures. The full pipeline (scan → series → analysis → marks) leaves the sharp originals unmarked and marks the clearly blurred copies, marks a set of only blurred copies as an all-blurry series, and scores the sharp originals of different scenes within a narrow band (the measure is absolute). Sources and licenses go into `fixtures/README.md` and, where a fixture needs attribution, the license notes. Kept small (a few MB in all).
- **Marks (unit):** series of 0, 1, 2 and many photos; blurry photos first, in the middle, last; scores just below and at the threshold; unjudged photos mixed in, a series with none judged (no series mark), a series of one sharp and otherwise unjudged photos; a series of one (never marked); rejecting the only sharp photo (series marked) and undoing it; accepted photos; manual series; a photo pinned single with a score (not marked); several series and single photos side by side (singles never marked); a photo blurry in a series at a larger gap and single at a smaller one.
- **Store (unit):** store and read back; a changed size or mtime hides a row; a photo with the same identity at another path (moved, renamed folder) finds its score; a new `analysis_version` empties only `analysis`; `NULL` rows count as measured; cleaning removes rows no photo matches and keeps the others; `clear` empties both tables; non-ASCII names.
- **Queue and pass (unit):** only photos in series of two or more at the gap; rejected photos are skipped but still make a series of two; a gap change or an edit adds the new series' photos and drops the queued photos that became single; newest first; resumes after a stop without measuring again; the priority set goes first, also when asked mid-batch; stops on the stop check within a batch; progress counts include photos measured before.
- **Tauri (unit):** `get_blur_marks` for a scan that is not current is empty; the series named by its newest shown photo also after a rejection of that photo; the gap sent by `set_analysis_gap` is the one measured.
- **UI (Vitest):** „Nieostre” in the viewer bar and on the strip thumbnail of a blurry photo, none for a sharp or unjudged one, none on grid tiles; „Nieostre” on the header of an all-blurry series, none otherwise, next to the edited pencil; the mark and the accepted check together on a strip thumbnail; marks of an old scan never shown; the pill note in all three languages with numbers in each locale's format, together with the EXIF note.
- **Mocked e2e (Playwright):** marks arrive while the grid is shown and the series header gets „Nieostre”; rejecting the only sharp photo of a series marks its header, „Cofnij” clears it; taking the sharp photo out of a series („Wyjmij z serii”) marks the rest, undo clears it; the viewer's bar and strip show the marks; a larger gap gets marks for its new series.
- **Real app (`e2e-app/`, one spec):** open a gallery from `fixtures/sharpness/`, wait for the pass; the blurred copies show „Nieostre” in the viewer, the sharp one does not, and the all-blurred set's header is marked; reject the sharp photo of a set, its header gets „Nieostre”; undo, the mark goes. Runs on all three CI platforms; locally on this Mac with the embedded WebDriver.

## Testing on this Mac

- **Everything above** runs here (M1, 16 GB): unit, mocked e2e and the real-app spec.
- **Fixture downloads:** the script downloads the Wikimedia burst with the public repo URL as contact in its User-Agent (allowed by the user on 2026-11-22); Flickr is only used if Wikimedia and scikit-image are not enough.
- **In the real app** (debug bundle, computer use), on the user's folders: the pass on the 34,000-photo folder on the external SSD (time, a smooth grid meanwhile, the pill, resuming after reopening), marks in the viewer and on headers, rejecting and undoing, an edit in the viewer, changing the gap, a refresh, opening another folder during the pass, small RAW previews of older Olympus cameras skipped. Every test rejection and edit is taken back afterwards, and the gap and view restored.
- **Not testable here:** the Windows machine (7 GB RAM, Takeout on a USB hard disk): whether the grid stays smooth there and how long the pass takes. The slice stays 🧪 for that part, as slices 15, 22 and 41 do.

## Changes in the 2026-12-01 revision

- **Size 2000 px instead of 2048.** The reduced JPEG decode only scales by 1/2, 1/4 and 1/8. A 12 MP phone photo (4000 × 3000) at 1/2 is 2000 px, just under 2048, so at 2048 it would be decoded at full size and resized: about four times the decoding work for the most common size. At 2000 px it decodes at 1/2 directly (4032-wide photos at 2016 and a slight resize, 48 MP ones at 1/4). The edges look the same at 2000 and 2048.
- **The viewer mark sits in line 1** after the format badge, not in line 2: line 2 is cut at its end in narrow windows ([Viewer](../domain/timeline.md#viewer)), so a mark there would vanish first.
- **Scores keyed by file identity** instead of by path, so moved and renamed photos keep their score without code to move rows.
- **The cache gate** (slice 15): the pass holds a share and stops for a move or emptying of the cache, like the EXIF pass; emptying the photo data empties the scores.
- **The gap reaches the backend** through a new command; the backend only learned it per `get_series` call until now.
- **Series of one and pinned single photos** are not measured or marked (edits and [slice 63](63-series-of-one.md) came after the first plan).
- **No `blurry` field on the viewer's photo details:** the viewer takes the marks from `get_blur_marks` like the grid, as it does with the accepted ids, so the bar and the strip use one source.
- **Testing** moved from the cloud container to this Mac, with a tuning stop on the user's galleries before the storage and UI are built.

## Decisions

Answered by the user on 2026-11-22:

1. **The score is not shown as a number;** the viewer only shows „Nieostre” on blurry photos. Sharp photos get no mark.
2. **The „Nieostre” marks are part of this slice** (photos in the viewer, all-blurry series headers in the grid), not left to slice 44.
3. **No score scale in the UI:** only the „Nieostre” mark.
4. **Measured at 2048 px** (2000 px proposed in this revision, see above).
5. **Real bursts:** the Wikimedia downloader names the public repo URL as its contact; a Flickr API key follows.
6. **Only series at the current gap** are measured.
7. **No star:** Sito does not suggest the sharpest photo of a series.

## To confirm in the review

1. **The all-blurry series mark sits on the series header in the grid** (the answer „only viewer” on 2026-11-22 was about the per-photo mark).
2. **2000 px instead of 2048** (see [Changes](#changes-in-the-2026-12-01-revision)).
3. **The viewer mark in line 1** after the format badge.
4. **No threshold field** in the „Pamięć podręczna” dialog: it is a cache dialog, and a threshold for a score that is never shown is hard to explain. The setting stays hidden until slice 44, which can add „Ostrość: łagodniej / ściślej” with its own view. Alternative: a field now.
5. **The tuning stop** ([step 2](#order-of-work)): which folders to run the dev tool on besides the 34,000-photo one, and whether the user wants to look at the edge cases (photos just above and below the threshold) before the default is set.

## Related

- [Slice 44](44-out-of-focus.md): reuses `analysis` (preparation, edges, tiles, store, queue, pass), the absolute score and the „Nieostre” strings; adds single photos, the mark on grid tiles, dismissing a mark, and the view in the „Widok” dropdown. Update its file when this slice ships.
- [Slice 18](18-exposure-weights.md): adds an exposure score and weights for a best-photo suggestion; whether to suggest a photo at all is open again there, since the user dropped the star here. The analysis table gets the histogram numbers ([slice 45](45-bad-exposure.md) reads them too).
- [Slice 21](21-faces-and-eyes.md): faces tell where the subject is, the fix for back-focus.
- [Slice 16](16-show-rejected.md): rejected photos shown in a series do not count for the series mark.
- [Slice 63](63-series-of-one.md): a series of one is not measured either way.
- [Slice 15](15-settings.md): the scores live in `photos.db` and are emptied with „Wyczyść dane zdjęć”; the pass respects the cache gate.

## Try

Are the blurred shots of your series marked „Nieostre”, and the sharp ones left alone? Do series where every shot is blurred get „Nieostre” in the grid?
