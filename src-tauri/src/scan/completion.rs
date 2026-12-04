//! The second pass of a quick first scan: reading the EXIF that the first
//! pass left pending, in the background while the timeline is in use.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::Serialize;
use sito_core::timeline::{Completion, Photo, complete_pending};
use tauri::{AppHandle, Emitter, Manager};

use super::photo_cache::{Pending, PhotoCacheState};
use super::state::{AppState, Generation};
use super::{SCAN_REFRESHED, ScanSummaryDto};
use crate::analysis;
use crate::cache_settings::gate::CacheGate;
use crate::reject::TIMELINE_CHANGED;
use crate::throttle::Throttle;

/// Event with the [`CompletingDto`] progress of the second pass.
pub const SCAN_COMPLETING: &str = "scan-completing";

/// How often at most the timeline is updated while the second pass runs:
/// every update makes the UI reload the timeline and its series.
const UPDATE_EVERY: Duration = Duration::from_secs(30);

/// How often at most the progress is sent to the UI; the core reports it
/// after every photo.
const PROGRESS_EVERY: Duration = Duration::from_secs(1);

/// Progress of the second pass, as sent to the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletingDto {
    /// The scan whose photos are being completed.
    scan_id: u64,
    /// Photos read so far.
    done: usize,
    /// Photos to read in total.
    total: usize,
}

/// Reads the pending EXIF of the photos of `root` (shown as scan `scan_id`)
/// on a blocking thread, updating that scan as it goes, then lets the
/// analysis pass start. Stops when another folder is opened after
/// `generation`, so the two do not share the disk, and when the cache is to
/// be moved or emptied (which starts it again afterwards); the photos not
/// read yet stay pending in the cache.
pub fn complete_in_background(app: AppHandle, root: PathBuf, scan_id: u64, generation: Generation) {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CacheGate>();
        let _share = gate.work();
        let pending = app.state::<PhotoCacheState>().pending(&root);
        if pending.photos.is_empty() {
            analysis::ready(&app, scan_id, generation);
            return;
        }
        log::info!(
            "reading EXIF of {} photos in the background ({} read before)",
            pending.photos.len(),
            pending.read
        );
        complete(&app, &pending, scan_id, generation);
    });
}

/// Progress of scan `scan_id` with `done` of `total` pending photos read,
/// counting the `already_read` photos of the folder too: a pass resumed after
/// an interruption goes on from where it stopped.
fn progress(scan_id: u64, already_read: usize, done: usize, total: usize) -> CompletingDto {
    CompletingDto {
        scan_id,
        done: already_read + done,
        total: already_read + total,
    }
}

/// Runs the second pass over `pending`, applying what it read to scan
/// `scan_id` at most every [`UPDATE_EVERY`] and in full once it finishes.
fn complete(app: &AppHandle, pending: &Pending, scan_id: u64, generation: Generation) {
    let cache = app.state::<PhotoCacheState>();
    let state = app.state::<AppState>();
    let gate = app.state::<CacheGate>();
    let mut unapplied: Vec<Photo> = Vec::new();
    let mut throttle = Throttle::new(UPDATE_EVERY, Instant::now());
    let mut progress_throttle = Throttle::new(PROGRESS_EVERY, Instant::now());
    let send = |done, total| {
        emit(
            app,
            SCAN_COMPLETING,
            progress(scan_id, pending.read, done, total),
        );
    };
    // Shows the status line now rather than after the first photos, which
    // take a while on a hard disk.
    send(0, pending.photos.len());
    let report = |done, total| {
        if done == total || progress_throttle.is_due(Instant::now()) {
            send(done, total);
        }
    };
    let completion = complete_pending(
        &pending.photos,
        |read| {
            cache.store(read);
            unapplied.extend_from_slice(read);
            if throttle.is_due(Instant::now())
                && state.update_photos(scan_id, &std::mem::take(&mut unapplied))
            {
                emit(app, TIMELINE_CHANGED, ());
            }
        },
        report,
        || !state.is_current(scan_id) || !state.is_latest(generation) || gate.is_closing(),
    );
    match completion {
        Completion::Finished if state.update_photos(scan_id, &unapplied) => {
            announce_finished(app, scan_id);
            analysis::ready(app, scan_id, generation);
        }
        // Stopped for the cache: what was read is cached and no longer
        // pending, so a pass started again would leave it out of the shown
        // timeline.
        Completion::Stopped
            if !unapplied.is_empty() && state.update_photos(scan_id, &unapplied) =>
        {
            emit(app, TIMELINE_CHANGED, ());
        }
        // Another scan replaced this one: nothing to show.
        Completion::Finished | Completion::Stopped => {}
    }
}

/// Tells the UI that the timeline of scan `scan_id` is complete.
fn announce_finished(app: &AppHandle, scan_id: u64) {
    let state = app.state::<AppState>();
    let summary = {
        let scan = state.scan();
        match scan.as_ref() {
            Some(scan) if scan.id == scan_id => ScanSummaryDto::new(scan_id, &scan.timeline),
            _ => return,
        }
    };
    emit(app, TIMELINE_CHANGED, ());
    emit(app, SCAN_REFRESHED, summary);
}

fn emit(app: &AppHandle, event: &str, payload: impl Serialize + Clone) {
    if let Err(err) = app.emit(event, payload) {
        log::warn!("cannot send {event}: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resumed_pass_counts_the_photos_read_before() {
        assert_eq!(
            progress(7, 8_200, 200, 26_400),
            CompletingDto {
                scan_id: 7,
                done: 8_400,
                total: 34_600,
            }
        );
    }
}
