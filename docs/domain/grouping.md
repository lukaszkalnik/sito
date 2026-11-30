# Grouping

## By time and camera

- Photos are sorted by capture time, newest first.
- A series holds the photos of **one camera** (EXIF make and model) taken in quick succession: two photos of the same camera that follow each other among that camera's photos belong to the same series when both have a capture time and were taken at most the **time gap** apart. Another camera's photos taken in between do not break the series. A series has at least two photos.
- Photos without a known camera (no EXIF make and model, or EXIF not read yet during the background pass of a first Takeout scan) are grouped like one more camera. Once the background pass reads their EXIF, they move to their camera's series.
- The default gap is 10 s; the user adjusts it per folder with a number input (1–60 s): − and + or the arrow keys step it by 1 s, a typed whole number in range applies once typing pauses for 300 ms (−, + and leaving the field apply at once), and leaving the field clamps an out-of-range value (or restores the gap if the field is empty).
- Photos dated only by the file never join a series (see [Photos](photos.md#capture-time)); slice 20 explores series without an EXIF date.
- Rejected photos still count when series are found, so a series keeps its shape after its weaker shots were rejected.

## Order on screen

- Each series is shown in one piece at the place of its **newest photo**. Photos outside series keep their place in time, so a single photo taken during a series of another camera comes after that series.
- The viewer steps through photos in the same order, so it goes through a series without jumping into another camera's photos.

## Several cameras at one event

- When a series overlaps in time (between its oldest and newest photo) with a series of another camera, its header also names its camera (e.g. „2 zdjęcia · 17:00:11–17:00:22 · Canon EOS R6”, or „nieznany aparat”). Other headers stay without it.
- Example: a golden wedding shot with a Canon EOS R6 and a Canon EOS 5D Mark III (683 photos). Grouping by time alone mixed both cameras in 20 of 101 series at 10 s; grouped per camera, there are 99 series and none mixes cameras.

## Series edited by hand

The user fixes series in the grid ([Timeline](timeline.md#editing-series)) and, for the photos of one series, in the viewer ([Timeline](timeline.md#editing-series-in-the-viewer)); Sito only suggests the automatic ones.

- **Edits:** „Podziel serię przed tym zdjęciem” (the photos before it stay one series, it and the photos after it form another), „Wyjmij z serii” (the photo becomes a single photo, the rest stays one series), „Dołącz do poprzedniej/następnej serii” (the photo joins the series of the photo shown before/after it; a series it came from keeps the rest), „Rozdziel serię” (every photo becomes a single photo). A part left with one photo becomes a single photo; rejected photos count, as they still belong to their series.
- **Pins:** an edit pins every photo it touches, to a manual series or as a single photo. An edited series stays exactly as the user left it, whatever the gap; pinned single photos stay single.
- **Pinned photos are barriers:** automatic grouping runs on the unpinned photos as before, but never links two photos of a camera across a pinned photo of that camera. So no automatic series forms "around" an edited one at a larger gap, and a pinned single photo inside a burst splits the burst around it at every gap.
- **Only what differs from automatic grouping stays edited:** after each edit, every part of the touched stretch of edited photos that automatic grouping would form anyway (with the stretch unpinned) is unpinned, as long as the series stay as the edit left them: a series with exactly the photos automatic grouping gives them, or a photo that would be single anyway. So joining a single photo to a series and taking it out again leaves nothing edited, joining it and ungrouping the series leaves only the series' photos edited (not the photo that was single anyway), and a cut joined back photo by photo ends unedited. Unpinned photos follow the gap again.
- **„Przywróć automatyczne grupowanie”** gives the whole stretch of edited photos around a photo back to automatic grouping: the run of pinned photos around it among its camera's photos, every photo of an edited series among them (also its photos that are gone for now), and so on. So it takes back a photo taken out of a series together with the rest of that series, and both parts of a cut, from any photo or header of them. The photos are grouped again at the current gap, so they may end up differently than before the edit, and series on both sides may join.
- Edits last: pins are kept by path in the action log, so they survive refreshes, reopening and restarts. Rejected photos stay in their manual series; photos trashed or gone leave it (and come back into it when restored). A manual series with one photo left shows as a series of one; with none left it is gone. Photos moved or renamed outside Sito keep their pin, like accepted marks ([Accepting](accepting.md)), also when „Cofnij” restores a photo under a new name.
- Labels (camera names on overlapping series) are worked out over manual and automatic series together. A manual series may mix cameras; it is labelled by the camera of its newest photo.
- **Edits are undone with „Cofnij”** (Ctrl+Z, the bar's button, the toast's button), in one history with rejections, newest first, also after a restart ([Rejecting](rejecting.md)). Each edit is logged in the action log with the pin every touched photo had before (none, single, or its manual series); undo writes those back, so the series look as they did right before the edit, at the current gap (unpinned photos follow the gap as they would have then). Undoing „Przywróć automatyczne grupowanie” brings the edited stretch back. An edit that changes no pin is not logged. The logged pins follow photos moved or renamed outside Sito (or restored under a new name) like the pins themselves; a gone photo's pin is put back too, so it comes back into its series when it returns. New manual series get ids above every id an undo could still put back, so two folders never end up sharing one.
- **What an undone edit points out:** only the photos whose own placement changed: from a series to single or back, into another series, or (while single) their pinned mark came or went. Each series after the undo is matched to the series before it that shares the most photos (one to one, larger overlaps first, ties to the newer series), so undoing „Wyjmij z serii” points out only the photo that came back, undoing a cut the photos of the smaller part, undoing „Rozdziel serię” the whole series. A series whose only change is its edited mark (or its manual id) points out nothing; the header's icon is cue enough. Rejected photos are never pointed out. „Przywróć automatyczne grupowanie” (in the viewer, the only place an edit pulses) points out the same, plus every photo that was not in the restored photo's series before (for a single photo: every other photo of its series now), since the viewer's strip shows that series: restoring from one part of a cut points out the other part too, even where it kept its own series.
- **Nested folders:** an edit is offered by „Cofnij” in the folder its photo is in, also when that folder is opened as a subfolder; an edit made with the parent open that also touched photos outside the subfolder still undoes cleanly there, just not to the exact grouping of the parent.

## Not built yet

Splitting time series by content: [slice 19](../slices/19-split-by-content.md).
