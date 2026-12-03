---
status: 🚧 in progress
---

# Slice 17 – Blurry photos in series

Planned on 2026-11-21 in a cloud session (Linux container, no access to the user's galleries) as „Sharpness suggestion”; revised after the user's corrections (an absolute measure instead of a relative one, 2026-11-21) and answers (2026-11-22, [Decisions](#decisions)). On 2026-11-22 the user dropped the star on the sharpest photo, so the slice no longer suggests a photo and was renamed. **Revised on 2026-12-01 on the user's Mac** against the code as it is after slices 14, 15, 22, 38, 59, 62 and 64 (cache gate, edits, three languages); what changed is listed in [Changes in the 2026-12-01 revision](#changes-in-the-2026-12-01-revision), and the user approved it the same day with single photos added ([Decisions](#decisions)).

## Idea

Sito measures how sharp each photo is, with a score that means the same for every photo, and marks the photos that look blurred as „Nieostre”, single photos as well as photos of series (single photos added by the user in the review on 2026-12-01). A series where no photo is sharp is marked too, so the user sees at once that it has no usable shot. The score itself is not shown.

- The app only marks; the user decides. A mark never moves or changes a file, and no photo is suggested as the best one (dropped by the user; see [Decisions](#decisions)).
- A relative score (the sharpest photo of a series = 100 %) was dropped too: it cannot say that every shot of a series missed focus. The absolute score can, and stays comparable between series and single photos.
- This builds the core of [slice 44](44-out-of-focus.md) (an absolute measure, the „Nieostre” mark on every photo in the viewer); slice 44 then adds the mark on grid tiles, dismissing a mark and the „Nieostre” view (see [Related](#related)).

## Behaviour

- **Which photos:** every photo of the open folder that is not rejected: photos of series and single photos alike. Since nothing depends on the gap, changing the gap or editing series never has to measure anything again; only the series marks are worked out anew.
- **The score** is a number from 0 to 100 (see [Measure](#measure)): roughly the share of the photo's sharpest edges that look sharp at the measured size. It is not shown in the app; it decides the marks, and the dev tool prints it. Photos the measure cannot judge (almost no edges: fog, a clear sky, a plain wall; a RAW file whose embedded preview is below 1024 px on its long edge; an unreadable file) get no mark.
- **„Nieostre” on a photo, in the viewer only:** a photo scoring below the **blur threshold** (a setting, default chosen by the user in [step 2](#order-of-work), e.g. 40) shows a „Nieostre” badge (en „Blurry”, de „Unscharf“) in line 1 of the viewer bar, after the format badge, whether it is single or in a series; a photo of a series also gets a small mark in the top-right corner of its strip thumbnail (the accepted check stays bottom right). Both have the tooltip „Zdjęcie wygląda na nieostre” (en „The photo looks blurry”, de „Das Foto wirkt unscharf“). Sharp photos and photos that cannot be judged get no mark. Grid tiles get no per-photo mark in this slice ([slice 44](44-out-of-focus.md)).
- **„Nieostre” on a series, in the grid:** when every judged photo of a series is below the threshold (and at least one was judged), its header gets a „Nieostre” badge after its text (after the edited pencil, if any), tooltip „Żadne zdjęcie tej serii nie jest ostre” (en „No photo in this series is sharp”, de „Kein Foto dieser Serie ist scharf“). The viewer's strip of such a series shows its photos' marks, no series mark.
- **What counts for the series mark:** only photos shown in the series: rejected, trashed and gone photos never count, so rejecting the only sharp photo of a series marks the series, and „Cofnij” takes the mark off again. The marks follow edits (also in the viewer), „Cofnij” of rejections and edits, the gap and refreshes, since they are worked out from the current series and the cached scores. Accepted photos count like any other.
- **Background analysis.** After a folder's scan (and after the EXIF pass of a first Takeout scan), Sito measures every photo not rejected, **newest first**, so marks fill in from the top of the grid down. The pill at the bottom centre ([Main window bar](../domain/timeline.md#main-window-bar)) shows „Ocena ostrości: 1234 z 34 000.” (en „Rating sharpness: 1,234 of 34,000.”, de „Schärfe wird bewertet: 1234 von 34.000.“), about once a second, counting the photos of the folder including those already measured, so a resumed pass goes on from where it stopped. Marks appear as they are computed, refreshed at most every 2 s.
- **The viewer's photo first.** When the viewer shows a photo not measured yet, it and the rest of its series are measured next, so the viewer gets its marks within a second.
- **Staying out of the way:** the pass runs on one thread, starts only once the folder's scan, refresh and EXIF pass are done (and starts again after a refresh), stops when another folder is opened, stops for a move or emptying of the cache ([Cache](../domain/cache.md)) and goes on afterwards, and waits while thumbnails are waiting to be rendered.
- **„Wyczyść dane zdjęć”** empties the scores with the rest of `photos.db`; the next opening of a folder measures its series again. Its text in the dialog already says the folder is read again; it gains nothing.

## Measure

Pure functions in `crates/core` on a grayscale image, no I/O. An absolute measure looks at **how wide edges are**, not how much detail there is: a sharp edge goes from dark to light within 1–2 px at a given size, a blurred one over many, whatever the scene. The approach follows established no-reference blur metrics (edge width, Marziliano et al. 2002; just-noticeable blur and CPBD, Ferzli & Karam 2009, Narvekar & Karam 2011).

1. **Fixed size.** Decode downscaled (the reduced-size JPEG decode of `decode_photo`, RAW through its embedded preview, TIFF's first page) and resize to **2000 px on the long edge** (see [the change from 2048](#changes-in-the-2026-12-01-revision)), grayscale. At 1024 px a 12 MP phone photo is shrunk four times and a slight miss of focus disappears; about 2000 px keeps it visible (decided by the user). Photos smaller than that are measured at their own size, if their long edge is at least 1024 px.
2. **Edges.** A slight blur (σ 0.7) first, which takes away the narrow edges of noise; edges within 4 % of the photo's sides do not count (drawn frames are always sharp). Sobel gradients; edge pixels are the local maxima of the gradient magnitude along the gradient direction (rounded to horizontal or vertical), with a low gradient threshold (so blurred edges are still found) and at least 35 levels between the edge's two sides. Each edge runs from the intensity minimum to the maximum on either side; its **width** is measured between 10 % and 90 % of that rise, interpolated, and corrected for the edge's angle to the axis.
3. **Comparable widths.** The widths of faint edges (contrast up to 50 levels) are divided by 1.4, since blur is harder to see on them (as in CPBD).
4. **Per tile:** tiles of 128×128 px; a tile with fewer than 128 edge pixels is skipped. The tile's score comes from its **narrowest edges** (the width 5 % of them stay below), **per axis** (each counting with at least 16 edges), the worse axis of the two: full up to 1.5 px, none from 4 px, linear in between. The narrowest edges, because blurred background edges share tiles with a sharp subject.
5. **Photo score = mean tile score of the best 10 % of judged tiles**, as 0–100; fewer than 4 judged tiles give no score.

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
- The blur threshold is a setting in the action log's settings (key `blur_threshold`, a whole number 0–100, the default when missing or invalid). No field in the cache dialog (decided on 2026-12-01).

## Code

Package by feature: `analysis` (shared by slices 17, 18, 44–46) and `blur` (this slice's marks).

- `crates/core/src/analysis.rs` + `analysis/`:
  - `prepare.rs`: decode and normalise to the grayscale image (`PreviewTooSmall` as an error variant), reusing `decode_photo` with `max_edge`; one decode for every measure, so slices 18/45 later run their histogram on the same pixels.
  - `edges.rs`: edge pixels and their widths; `sharpness.rs`: `fn sharpness(image: &GrayImage) -> Option<Sharpness>` (`Sharpness` a newtype over `u8`, 0–100, built through `TryFrom`); `tiles.rs`: the tile grid and the best-share selection, generic over a per-tile measure.
  - `store.rs`: the `analysis` table on `PhotoCache`'s connection (scores of a list of photos, store a batch, clean, version check); SQL stays in core's data layer.
  - `queue.rs`: the order of work as pure logic (the photos not rejected and not measured, newest first, a priority set that goes first, photos added or removed by a refresh or an undo); `pass.rs`: runs the queue in batches of 50 with a measure function, a store function, progress and a stop check, all injected, no threads (the caller drives it).
- `crates/core/src/blur.rs`: `fn blur_marks(grouping: &Grouping, scores: &Scores, threshold: BlurThreshold) -> BlurMarks`, pure: the blurry photos (positions, single or not), and per series `SeriesFocus { HasSharp, AllBlurry, NotJudged }`.
- **Tuning tools** (see [Choosing the threshold](#choosing-the-threshold)):
  - `crates/core/examples/sharpness.rs`: `cargo run --release -p sito-core --example sharpness -- <folder> [--json]` measures every photo of a folder without the app and without touching the cache, and prints each photo's path, score, series and time to measure (as JSON lines with `--json`);
  - `scripts/flickr_sample.py`: downloads the Flickr sample;
  - `scripts/sharpness_report.py`: runs the example on a folder and writes a local HTML page with a threshold slider.
- `src-tauri/src/analysis.rs` (+ `analysis/`):
  - the pass thread: one long-lived thread woken by a condition variable (scan done, refresh done, EXIF pass done, a photo restored, priority asked, cache back after a move), stopping on a new `Generation`, on a scan that is no longer current, and on `CacheGate::is_closing`; holds a gate share per batch, never across waiting;
  - waiting for thumbnails: the thumbnail worker pool gets a count of queued and running jobs and a way to wait until it is idle, which the pass checks before each photo;
  - events `analysis-progress` (throttled to 1 s with `throttle.rs`) and `blur-marks-changed` (at most every 2 s, and when the pass ends); commands `get_blur_marks(maxGapSeconds)` → `{ blurryPhotos: id[], blurrySeries: id[] }` (a series named by the id of its newest photo shown) and `prioritize_analysis(id)` (the viewer's shown photo; its series goes first).
- UI: `ui/src/features/blur/` (`api.ts`, `useBlurMarks(scanId, gap)` holding the marks like `useAcceptedIds`, reloaded on `blur-marks-changed` and timeline changes; `BlurBadge` for the viewer bar and the series header, `BlurMark` for the strip thumbnail, in the viewer's dark colours there); the pill note in `ScanNotes`; strings in `pl.json`, `en.json`, `de.json` (plural-free: the counts are numbers in a sentence, formatted per locale).
- `docs/domain/`: a new topic `sharpness.md` (what is measured, the marks, the pass, known limits), linked from the index; `timeline.md` (pill, viewer bar, strip, series header) and `cache.md` (the scores in `photos.db`) point to it.

## Choosing the threshold

The user picks the default blur threshold by looking at photos, not at numbers (asked on 2026-12-01).

- **The sample:** `scripts/flickr_sample.py` downloads about 300 photos from Flickr into `~/sito-tuning/flickr/` (outside the repo; never committed). It searches photos with a free license (CC0, public domain mark, CC BY, CC BY-SA) at 2048 px or more, half from everyday searches (people, family, street, pets, landscape, food) and half from searches for blurry shots („blurry”, „out of focus”, „motion blur”, „camera shake”), and keeps photos from phones and cameras that carry EXIF (so they are as close to the user's own as Flickr gets). Each photo's title, author, license and page go into `sources.json` next to them. The script reads the API key from `~/.config/sito-dev/flickr-api-key` and sends a User-Agent naming the public repo URL; it pauses between requests and stays well under Flickr's limit of 3600 calls an hour.
- **Until the API key is approved** (requested by the user on 2026-12-01; Flickr approves keys by hand), Claude gathers a first sample in the user's Chrome (Claude in Chrome, allowed by the user on 2026-12-01): it searches Flickr with the same license filter and searches, opens each photo's page to check its license and EXIF, and saves the 2048 px (or original) size into `~/sito-tuning/flickr/`, with its title, author, license and page in `sources.json` in the script's format. About 100 photos, half everyday and half blurry, are enough for a first run of the page; once the key arrives, `flickr_sample.py` tops the sample up to about 300 and skips the photos already there.
- **The page:** `scripts/sharpness_report.py <folder>` runs the example on the folder and writes `report.html` next to the photos, with 400 px thumbnails. It works on the Flickr sample and, unchanged, on any of the user's own folders. The page stays on the machine: Claude opens it in the browser pane through a local server (`localhost`), and it is never published.
- **On the page:**
  - a **threshold slider** (0–100) with the value shown large; the photos sort into two columns, „Ostre” and „Nieostre”, as the slider moves, plus a third, „Nie do oceny”, for photos the measure cannot judge;
  - in each column, the photos closest to the threshold come first, since those decide it; each tile shows its score;
  - a click opens the photo at 100 % (blur only shows at full size), with ←/→ to step;
  - optionally the user marks a photo as „ostre” or „nieostre” themselves (keys S and B, or buttons): the page then counts how many of those photos the slider puts in the wrong column and shows the threshold with the fewest mistakes;
  - „Kopiuj wynik” copies a short text with the threshold and the user's own marks (file names only), to paste into the chat. Marks are kept in the page's local storage, so closing it loses nothing.
- **What comes back:** the user tells Claude the value (or pastes the result). With the user's marks, Claude can also tune the measure's constants (contrast threshold, best share of tiles) to separate the two groups better, and re-run the page; the default threshold is then set from the final run.

### Flickr API key

1. Sign in at flickr.com (a free account is enough).
2. Open https://www.flickr.com/services/apps/create/apply/, choose „Apply for a non-commercial key”, name the app e.g. „Sito tuning sample” and describe it as downloading freely licensed photos to test a sharpness measure.
3. Flickr shows a **Key** and a **Secret**; only the Key is needed (searching and downloading public photos needs no sign-in).
4. Save it in a file outside the repository, so it is never pasted into the chat or committed:

   ```bash
   mkdir -p ~/.config/sito-dev && pbpaste > ~/.config/sito-dev/flickr-api-key && chmod 600 ~/.config/sito-dev/flickr-api-key
   ```

   (copy the Key first; the command writes the clipboard to the file). Claude then only checks that the file exists, never prints it.

## Progress

- **Step 1 done on 2026-12-01:** `crates/core/src/analysis/` (`prepare`, `edges`, `tiles`, `sharpness`, unit tests on synthetic images), the `sharpness` example, `scripts/flickr_sample.py`, `scripts/sharpness_report.py` with its page in `scripts/sharpness_report/` (the page's logic is tested with `node --test scripts/sharpness_report/`, the Python side with `uv run --with pillow python -m unittest discover -s scripts -p "test_*.py"`). The first unit tests showed that the planned measure (width from extreme to extreme, sharp-or-not per edge, all edges of a tile together) jumped from 100 to 0 within one σ step and missed motion blur, so it became the measure described in [Measure](#measure) (10–90 % width, graded credit, weaker axis per tile). On the synthetic scene (measured): σ 0 → 97, σ 1 → 79, σ 1.5 → 58, σ 2 → 36, σ 2.5 → 19, σ 4 → 2; 9 px motion blur → 24. The constants are still guesses for step 2.
- **Fixtures moved to step 3:** `fixtures/sharpness/` and its integration test need the pipeline's marks (step 3–4) and a few photos of the Flickr sample, so they are made with the storage and pass.
- **Step 2: the page is ready and waits for the user's threshold (2026-12-03).**
  - **Sample:** 74 Flickr photos (50 everyday, 24 blurry) in `~/sito-tuning/flickr/` with `sources.json`. Their license and EXIF camera were checked by a script fetching Flickr's pages inside the user's signed-in Chrome, not by opening each page as planned; that is not to be repeated. The user will probably not get an API key (2026-12-03), so the sample stays as it is unless the user decides otherwise; their own folders can fill gaps. `flickr_sample.py` has never run against the API.
  - **Page:** built by `sharpness_report.py`, served with `python3 -m http.server --bind 127.0.0.1 --directory ~/sito-tuning/flickr 8017`, at `http://127.0.0.1:8017/report.html`. Tried in the browser pane: slider, columns, full size, stepping, marking, mistake count; not „Kopiuj wynik”.
  - **First scores:** everyday 34–100 (median about 84); the blurry half 0–98 (2 not judged), so many of its photos score like sharp ones. Its group is only the search it came from; the user's marks decide. Artistic blur and sharp parts in a blurred photo are likely reasons, not checked yet.
  - **Timing (external SSD, M1):** 5,201 photos of 2016 in 19.5 min on one thread, 222 ms each (152 decode and resize, 70 measure): about 2.1 h for 34,000, **over the one-hour limit**. On a small folder (about 150 photos) two threads took 13.7 s and one 25.8 s (run second, with warm file cache), so two threads alone would come to about 1.1 h. Proposal: two threads and a faster measure (gradient magnitudes are computed again for neighbours); to be decided by the user before step 3.

  - **Tuned on the user's marks (2026-12-03):** 45 sharp, 29 blurry (in `~/sito-tuning/marks.txt`). The first measure had AUC 0.665 and 24 of 72 leave-one-out errors; searching 1,024 settings led to smoothing, the margin, contrast 35 and 128 edges per tile. With 25 % best tiles the prototype had AUC 0.872 and 16 of 71 leave-one-out errors (nested cross-validation of the whole search: 25 % errors, against 36 % for calling everything sharp); 10 % was kept, within the noise of that, because at 25 % a sharp subject on a blurred background loses points. Same photos tuned and tested, so expect a little less on others.
  - **The committed 10 % version** of that measure had AUC 0.857 and 21 of 71 leave-one-out errors. The user saw that it ranked photos wrongly (a sharp portrait with a blurred background below soft ones, small sharp parts in blurred photos).
  - **„Nieostre” means nothing in the photo is sharp** (decided by the user on 2026-12-03), not that the subject is soft; the latter needs subject detection ([slice 21](21-faces-and-eyes.md)).
  - **Narrowest edges (2026-12-03, in the code):** at threshold 50 it catches 11 of 26 judged blurry Flickr photos and marks none of 45 sharp ones; sharp ones score 86 and more except one (57). AUC 0.838, because many scores are exactly 100, 17 of 71 leave-one-out errors. Same photos tuned and tested. One more planned property changed: a sharp scene with one kind of clean edge (checkerboard) scores 64, so sharp scenes no longer score alike (they stay above 50, their σ 2 copies below; a unit test checks it). On the synthetic scene: σ 0 → 93, σ 0.5 → 87, σ 1 → 72, σ 1.5 → 38, σ 2 → 6.
  - **Own folders:** 2004, 2005, 2006, 2007, 2015 – Chamonix (2,955 judged photos): 14 score below 50, 26 below 60. **Validation set, waiting for the user's marks:** 75 copies in `~/sito-tuning/own/` (40 random, 35 of the lowest scores; `own-picks.json`), page at `http://127.0.0.1:8018/report.html`. Proposed threshold: 50. The originals were only read.
  - **Timing (not yet met):** on a folder of about 150 photos, warm cache: 163 ms per photo on one thread, 12.6 s for two threads against 24.4 s for one. Extrapolated to 34,000: about 1.5 h on one thread, about 48 min on two; not repeated on the large folder.

## Order of work

1. **Measure and tuning tools** (core and scripts only): `prepare`, `edges`, `tiles`, `sharpness`, their unit tests on synthetic images, the example, `flickr_sample.py`, `sharpness_report.py`. (The fixture sets moved to step 3, see [Progress](#progress).)
2. **Choosing the threshold, with the user** (a stop): Claude downloads the Flickr sample, opens the page in the browser pane, and the user experiments and names the value ([Choosing the threshold](#choosing-the-threshold)); the page can be run on the user's own folders as well. Claude also times the example on the 34,000-photo folder on the external SSD; if measuring all its photos would take more than about an hour, the plan is revised before going on (e.g. two threads, or a smaller size).
3. **Storage and pass** (core and Tauri), with their tests, and the fixture sets `fixtures/sharpness/` with their integration test.
4. **Marks and UI**, mocked e2e tests.
5. **Real-app spec, test in the real app on this Mac** (debug bundle, computer use), domain files, slice done.

## Tests

Cases, listed before writing them:

- **Measure (unit, synthetic images):** a step edge blurred with growing Gaussian σ gives growing widths and falling scores (strictly); a sharp pattern scores near 100, the same pattern at σ 2 and 4 well below; the score of a sharp image barely changes with its contrast and texture (a checkerboard, sparse lines, a low-contrast pattern), unlike a Laplacian variance; a sharp subject on a blurred background scores like the subject alone; a blurred subject on a sharp background (back-focus) is recorded as a known limit; motion blur lowers it; a uniform image and too few edges give no score; rotation by 90° gives the same score; images smaller than a tile, 1×1, 0×0, very wide panoramas; a preview below 1024 px gives `PreviewTooSmall`; added noise on a blurred image does not make it score as sharp.
- **Real photos (integration, `fixtures/sharpness/`):** a handful of real photos with a free license (scikit-image sample photos, CC0 / public domain; a real burst from Wikimedia Commons, e.g. „Kautex Baustelle 2016-08-25 – 01…11”, CC BY-SA 4.0; a few of the Flickr sample with CC0 or CC BY), scaled to about 2400 px, each with copies blurred by known amounts (defocus σ 1, 2, 4; motion blur) and with noise; each set is one series by EXIF time, plus one sharp and one blurred single photo. Made by a script in `scripts/` like the other fixtures. The full pipeline (scan → series → analysis → marks) leaves the sharp originals unmarked and marks the clearly blurred copies and the blurred single photo, marks a set of only blurred copies as an all-blurry series, and scores the sharp originals of different scenes within a narrow band (the measure is absolute). Sources and licenses go into `fixtures/README.md` and, where a fixture needs attribution, the license notes. Kept small (a few MB in all).
- **Marks (unit):** series of 0, 1, 2 and many photos; blurry photos first, in the middle, last; scores just below and at the threshold; unjudged photos mixed in, a series with none judged (no series mark), a series of one sharp and otherwise unjudged photos; a series of one; single photos, blurry and sharp, also pinned single by an edit, beside series (marked as photos, never as a series); rejecting the only sharp photo (series marked) and undoing it; accepted photos; manual series; a photo blurry in a series at one gap and single at another (marked at both).
- **Store (unit):** store and read back; a changed size or mtime hides a row; a photo with the same identity at another path (moved, renamed folder) finds its score; a new `analysis_version` empties only `analysis`; `NULL` rows count as measured; cleaning removes rows no photo matches and keeps the others; `clear` empties both tables; non-ASCII names.
- **Queue and pass (unit):** every photo not rejected, single or in a series; newest first; photos added by a refresh or restored by an undo are queued, rejected ones dropped; resumes after a stop without measuring again; the priority set goes first, also when asked mid-batch; stops on the stop check within a batch; progress counts include photos measured before.
- **Tauri (unit):** `get_blur_marks` for a scan that is not current is empty; the series named by its newest shown photo also after a rejection of that photo; marks for another gap come without measuring anything.
- **Tuning tools:** the report script on a tiny folder (unit test in Python: the columns for a few thresholds, the threshold with the fewest mistakes, the copied result); the example's JSON lines parsed by it.
- **UI (Vitest):** „Nieostre” in the viewer bar for a blurry photo, single or in a series, and on the strip thumbnail of a blurry photo of a series; none for a sharp or unjudged one; none on grid tiles; „Nieostre” on the header of an all-blurry series, none otherwise, next to the edited pencil; the mark and the accepted check together on a strip thumbnail; marks of an old scan never shown; the pill note in all three languages with numbers in each locale's format, together with the EXIF note.
- **Mocked e2e (Playwright):** marks arrive while the grid is shown and the series header gets „Nieostre”; rejecting the only sharp photo of a series marks its header, „Cofnij” clears it; taking the sharp photo out of a series („Wyjmij z serii”) marks the rest, undo clears it; the viewer's bar and strip show the marks, also for a single photo; a larger gap marks its new series without a pass.
- **Real app (`e2e-app/`, one spec):** open a gallery from `fixtures/sharpness/`, wait for the pass; the blurred copies and the blurred single photo show „Nieostre” in the viewer, the sharp ones do not, and the all-blurred set's header is marked; reject the sharp photo of a set, its header gets „Nieostre”; undo, the mark goes. Runs on all three CI platforms; locally on this Mac with the embedded WebDriver.

## Testing on this Mac

- **Everything above** runs here (M1, 16 GB): unit, mocked e2e and the real-app spec.
- **Downloads:** the Flickr sample, first through the user's Chrome and later with the user's key ([Flickr API key](#flickr-api-key)); the Wikimedia burst for the fixtures with the public repo URL as contact in its User-Agent (allowed by the user on 2026-11-22).
- **In the real app** (debug bundle, computer use), on the user's folders: the pass on the 34,000-photo folder on the external SSD (time, a smooth grid meanwhile, the pill, resuming after reopening), marks in the viewer (single photos and series) and on headers, rejecting and undoing, an edit in the viewer, changing the gap, a refresh, opening another folder during the pass, small RAW previews of older Olympus cameras skipped. Every test rejection and edit is taken back afterwards, and the gap and view restored.
- **Not testable here:** the Windows machine (7 GB RAM, Takeout on a USB hard disk): whether the grid stays smooth there and how long the pass takes. The slice stays 🧪 for that part, as slices 15, 22 and 41 do.

## Changes in the 2026-12-01 revision

- **Size 2000 px instead of 2048.** The reduced JPEG decode only scales by 1/2, 1/4 and 1/8. A 12 MP phone photo (4000 × 3000) at 1/2 is 2000 px, just under 2048, so at 2048 it would be decoded at full size and resized: about four times the decoding work for the most common size. At 2000 px it decodes at 1/2 directly (4032-wide photos at 2016 and a slight resize, 48 MP ones at 1/4). The edges look the same at 2000 and 2048.
- **The viewer mark sits in line 1** after the format badge, not in line 2: line 2 is cut at its end in narrow windows ([Viewer](../domain/timeline.md#viewer)), so a mark there would vanish first.
- **Single photos are measured and marked too** (the user's review): every photo not rejected is measured, newest first, so the gap no longer decides what is measured and the backend needs no gap of its own; `get_blur_marks` takes the gap only to work out the series marks.
- **Scores keyed by file identity** instead of by path, so moved and renamed photos keep their score without code to move rows.
- **The cache gate** (slice 15): the pass holds a share and stops for a move or emptying of the cache, like the EXIF pass; emptying the photo data empties the scores.
- **No `blurry` field on the viewer's photo details:** the viewer takes the marks from `get_blur_marks` like the grid, as it does with the accepted ids, so the bar and the strip use one source.
- **The threshold is chosen by the user on a page with a slider** over a Flickr sample (and optionally their own folders), before the storage and UI are built.
- **Testing** moved from the cloud container to this Mac.

## Decisions

Answered by the user on 2026-11-22:

1. **The score is not shown as a number;** the viewer only shows „Nieostre” on blurry photos. Sharp photos get no mark.
2. **The „Nieostre” marks are part of this slice** (photos in the viewer, all-blurry series headers in the grid), not left to slice 44.
3. **No score scale in the UI:** only the „Nieostre” mark.
4. **Measured at 2048 px** (changed to 2000 px on 2026-12-01, below).
5. **Real bursts:** the Wikimedia downloader names the public repo URL as its contact; a Flickr API key follows.
6. **Only series at the current gap** are measured (replaced on 2026-12-01, below).
7. **No star:** Sito does not suggest the sharpest photo of a series.

Answered by the user on 2026-12-01:

8. **Single photos are marked „Nieostre” too**, so every photo is measured.
9. **The all-blurry series mark sits on the series header in the grid.**
10. **2000 px** instead of 2048.
11. **The viewer mark in line 1** after the format badge.
12. **No threshold field** in the „Pamięć podręczna” dialog; the setting stays hidden until slice 44.
13. **The threshold is chosen by the user** on a page showing the photos as sharp or blurry for any value, over a Flickr sample; the user provides a Flickr API key.

## Related

- [Slice 44](44-out-of-focus.md): reuses `analysis` (preparation, edges, tiles, store, queue, pass), the absolute score, the marks of every photo and the „Nieostre” strings; adds the mark on grid tiles, dismissing a mark, and the view in the „Widok” dropdown. Update its file when this slice ships.
- [Slice 18](18-exposure-weights.md): adds an exposure score and weights for a best-photo suggestion; whether to suggest a photo at all is open again there, since the user dropped the star here. The analysis table gets the histogram numbers ([slice 45](45-bad-exposure.md) reads them too).
- [Slice 21](21-faces-and-eyes.md): faces tell where the subject is, the fix for back-focus.
- [Slice 16](16-show-rejected.md): rejected photos shown in a series do not count for the series mark.
- [Slice 63](63-series-of-one.md): a series of one gets the series mark like any series; whatever slice 63 decides about showing it applies to the mark too.
- [Slice 15](15-settings.md): the scores live in `photos.db` and are emptied with „Wyczyść dane zdjęć”; the pass respects the cache gate.

## Try

Open a photo you know is blurred, single or in a series: does the viewer say „Nieostre”, and do sharp photos stay unmarked? Do series where every shot is blurred get „Nieostre” in the grid?
