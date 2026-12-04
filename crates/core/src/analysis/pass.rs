//! The analysis pass: measures the photos of the queue (see [`super::queue`])
//! in batches and stores the results. What it measures with, where it
//! stores, how it reports progress and when it stops are given by a
//! [`PassHost`]; the pass itself starts no threads.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::measurement::{Measurement, Unreadable};
use super::queue::SeriesPhotos;
use super::store::is_storable;
use crate::timeline::Photo;

/// Photos measured between two looks at the queue: a change of the series
/// waits at most this long, and the results reach the store in one
/// transaction.
pub const BATCH: usize = 50;

/// What the pass works on: the series photos as they are now, and the photo
/// whose series goes first.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// The photos of the series at the gap in use.
    pub series: SeriesPhotos,
    /// The photo whose series is measured first (the one the viewer shows).
    pub priority: Option<PathBuf>,
}

/// Whether the pass goes on, at a point where it may stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interrupt {
    /// Nothing changed: go on.
    Continue,
    /// The series or the priority changed: end the batch and look at the
    /// queue again.
    Replan,
    /// Stop now (another folder, the cache about to move): the photos
    /// measured so far are stored.
    Stop,
}

/// How far the pass is: `done` of the `total` series photos are measured,
/// counting those measured before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Series photos measured.
    pub done: usize,
    /// Series photos in all.
    pub total: usize,
}

/// How a batch ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchEnd {
    /// Photos are left to measure.
    More,
    /// Every series photo is measured.
    Done,
    /// Stopped (see [`Interrupt::Stop`]), or there is nothing to work on.
    Stopped,
}

/// What the pass is given to work with.
pub trait PassHost {
    /// The series as they are now; `None` when there is nothing to work on
    /// any more (the folder is no longer shown).
    fn snapshot(&mut self) -> Option<Snapshot>;

    /// For each of `photos`, whether its result is stored already.
    fn stored(&mut self, photos: &[&Photo]) -> Vec<bool>;

    /// Measures `photo`.
    ///
    /// # Errors
    ///
    /// [`Unreadable`] when the file cannot be read now.
    fn measure(&mut self, photo: &Photo) -> Result<Measurement, Unreadable>;

    /// Stores `results`; `false` if they could not be stored.
    fn store(&mut self, results: &[(&Photo, Measurement)]) -> bool;

    /// Reports how far the pass is, after every photo.
    fn progress(&mut self, progress: Progress);

    /// Whether to go on, asked before every photo.
    fn interrupt(&mut self) -> Interrupt;
}

/// The pass over one folder. It keeps the photos measured but not stored
/// (no modification time, an unreadable file, a store that failed), so
/// they are not measured again while the folder stays open; a new folder
/// gets a new pass.
#[derive(Debug, Default)]
pub struct Pass {
    unstored: HashMap<PathBuf, Measurement>,
}

impl Pass {
    /// Runs batches until every series photo is measured or the host stops
    /// the pass.
    pub fn run(&mut self, host: &mut impl PassHost) -> BatchEnd {
        loop {
            match self.run_batch(host) {
                BatchEnd::More => {}
                end @ (BatchEnd::Done | BatchEnd::Stopped) => return end,
            }
        }
    }

    /// Looks at the queue and measures up to [`BATCH`] photos of it, fewer
    /// when the host asks to replan or stop.
    pub fn run_batch(&mut self, host: &mut impl PassHost) -> BatchEnd {
        if host.interrupt() == Interrupt::Stop {
            return BatchEnd::Stopped;
        }
        let Some(snapshot) = host.snapshot() else {
            return BatchEnd::Stopped;
        };
        let measured = self.measured(host, &snapshot.series);
        let pending = snapshot.series.pending(
            |photo| measured.contains(photo.path.as_path()),
            snapshot.priority.as_deref(),
        );
        let total = snapshot.series.len();
        let mut progress = Progress {
            done: total - pending.len(),
            total,
        };
        host.progress(progress);
        if pending.is_empty() {
            return BatchEnd::Done;
        }
        let mut results = Vec::new();
        let mut end = BatchEnd::More;
        for photo in pending.into_iter().take(BATCH) {
            match host.interrupt() {
                Interrupt::Continue => {}
                Interrupt::Replan => break,
                Interrupt::Stop => {
                    end = BatchEnd::Stopped;
                    break;
                }
            }
            match host.measure(photo) {
                Ok(measurement) => results.push((photo, measurement)),
                Err(_) => {
                    self.unstored
                        .insert(photo.path.clone(), Measurement::Unjudged);
                }
            }
            progress.done += 1;
            host.progress(progress);
        }
        self.store(host, &results);
        end
    }

    /// The measurements of photos that were not stored, by path.
    #[must_use]
    pub fn unstored(&self) -> &HashMap<PathBuf, Measurement> {
        &self.unstored
    }

    /// The paths of the series photos measured already, stored or not.
    fn measured<'a>(
        &self,
        host: &mut impl PassHost,
        series: &'a SeriesPhotos,
    ) -> HashSet<&'a Path> {
        let photos: Vec<&Photo> = series.photos().collect();
        let stored = host.stored(&photos);
        photos
            .into_iter()
            .zip(stored)
            .filter(|(photo, stored)| *stored || self.unstored.contains_key(&photo.path))
            .map(|(photo, _)| photo.path.as_path())
            .collect()
    }

    /// Stores `results`, keeping those that cannot be stored in memory.
    fn store(&mut self, host: &mut impl PassHost, results: &[(&Photo, Measurement)]) {
        if results.is_empty() {
            return;
        }
        let stored = host.store(results);
        for (photo, measurement) in results {
            if !stored || !is_storable(photo) {
                self.unstored.insert(photo.path.clone(), *measurement);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::time::{Duration, UNIX_EPOCH};

    use chrono::{NaiveDate, NaiveDateTime};

    use super::*;
    use crate::analysis::EdgeWidth;
    use crate::metadata::Orientation;
    use crate::timeline::{ExifInfo, TimeSource};

    fn photo(name: &str, seconds: i64) -> Photo {
        Photo {
            path: PathBuf::from(format!("/g/{name}.jpg")),
            size: 1,
            modified: Some(UNIX_EPOCH + Duration::from_secs(1)),
            taken_at: noon() - chrono::Duration::seconds(seconds),
            time_source: TimeSource::Exif,
            exif: ExifInfo::Read {
                orientation: Orientation::NORMAL,
                camera: None,
            },
            sidecar: None,
            companion: None,
        }
    }

    fn noon() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2024, 6, 1)
            .and_then(|d| d.and_hms_opt(12, 0, 0))
            .unwrap()
    }

    /// `count` series of `size` photos each, named `s<series>p<photo>`.
    fn series(count: usize, size: usize) -> SeriesPhotos {
        let lists: Vec<Vec<Photo>> = (0..count)
            .map(|s| {
                (0..size)
                    .map(|p| photo(&format!("s{s}p{p}"), i64::try_from(s * 100 + p).unwrap()))
                    .collect()
            })
            .collect();
        SeriesPhotos::from(lists)
    }

    fn name(path: &Path) -> String {
        path.file_stem().unwrap().to_string_lossy().into_owned()
    }

    /// Changes the host's snapshot after the given number of photos measured.
    type AfterMeasure = Box<dyn FnMut(&mut Option<Snapshot>, usize)>;

    /// A host keeping results in memory, with scripted interrupts.
    #[derive(Default)]
    struct FakeHost {
        snapshot: Option<Snapshot>,
        stored: HashMap<PathBuf, Measurement>,
        measured: Vec<String>,
        progress: Vec<Progress>,
        /// Interrupts to give, in order, before `Continue` for the rest.
        interrupts: VecDeque<Interrupt>,
        /// Photos whose files cannot be read.
        unreadable: HashSet<String>,
        store_fails: bool,
        /// Run after every measured photo, e.g. to change the snapshot.
        after_measure: Option<AfterMeasure>,
    }

    impl FakeHost {
        fn with(series: SeriesPhotos) -> Self {
            Self {
                snapshot: Some(Snapshot {
                    series,
                    priority: None,
                }),
                ..Self::default()
            }
        }
    }

    impl PassHost for FakeHost {
        fn snapshot(&mut self) -> Option<Snapshot> {
            self.snapshot.clone()
        }

        fn stored(&mut self, photos: &[&Photo]) -> Vec<bool> {
            photos
                .iter()
                .map(|photo| self.stored.contains_key(&photo.path))
                .collect()
        }

        fn measure(&mut self, photo: &Photo) -> Result<Measurement, Unreadable> {
            let name = name(&photo.path);
            self.measured.push(name.clone());
            if let Some(after) = self.after_measure.as_mut() {
                after(&mut self.snapshot, self.measured.len());
            }
            if self.unreadable.contains(&name) {
                return Err(Unreadable {
                    path: photo.path.clone(),
                    source: std::io::Error::other("gone"),
                });
            }
            Ok(Measurement::Judged(EdgeWidth::from(100)))
        }

        fn store(&mut self, results: &[(&Photo, Measurement)]) -> bool {
            if self.store_fails {
                return false;
            }
            for (photo, measurement) in results {
                if is_storable(photo) {
                    self.stored.insert(photo.path.clone(), *measurement);
                }
            }
            true
        }

        fn progress(&mut self, progress: Progress) {
            self.progress.push(progress);
        }

        fn interrupt(&mut self) -> Interrupt {
            self.interrupts.pop_front().unwrap_or(Interrupt::Continue)
        }
    }

    #[test]
    fn measures_every_series_photo_in_batches_and_stores_them() {
        let mut host = FakeHost::with(series(30, 3));
        let mut pass = Pass::default();

        assert_eq!(pass.run_batch(&mut host), BatchEnd::More);
        assert_eq!(host.measured.len(), BATCH);
        assert_eq!(host.stored.len(), BATCH);

        assert_eq!(pass.run(&mut host), BatchEnd::Done);
        assert_eq!(host.measured.len(), 90);
        assert_eq!(host.stored.len(), 90);
        assert_eq!(host.measured[..3], ["s0p0", "s0p1", "s0p2"]);
    }

    #[test]
    fn nothing_to_measure_is_done_at_once() {
        let mut host = FakeHost::with(SeriesPhotos::default());
        assert_eq!(Pass::default().run(&mut host), BatchEnd::Done);
        assert_eq!(host.measured, Vec::<String>::new());
        assert_eq!(host.progress, [Progress { done: 0, total: 0 }]);
    }

    #[test]
    fn no_folder_stops_the_pass() {
        let mut host = FakeHost::default();
        assert_eq!(Pass::default().run(&mut host), BatchEnd::Stopped);
    }

    #[test]
    fn a_resumed_pass_measures_nothing_again_and_counts_what_was_done() {
        let mut host = FakeHost::with(series(2, 3));
        host.interrupts = VecDeque::from([
            Interrupt::Continue,
            Interrupt::Continue,
            Interrupt::Continue,
            Interrupt::Continue,
            Interrupt::Stop,
        ]);
        assert_eq!(Pass::default().run(&mut host), BatchEnd::Stopped);
        assert_eq!(host.measured, ["s0p0", "s0p1", "s0p2"]);
        assert_eq!(
            host.stored.len(),
            3,
            "what was measured before stopping is stored"
        );

        host.progress.clear();
        assert_eq!(Pass::default().run(&mut host), BatchEnd::Done);

        assert_eq!(host.measured[3..], ["s1p0", "s1p1", "s1p2"]);
        assert_eq!(host.progress[0], Progress { done: 3, total: 6 });
        assert_eq!(host.progress.last(), Some(&Progress { done: 6, total: 6 }));
    }

    #[test]
    fn a_stop_before_the_batch_measures_nothing() {
        let mut host = FakeHost::with(series(1, 2));
        host.interrupts = VecDeque::from([Interrupt::Stop]);
        assert_eq!(Pass::default().run_batch(&mut host), BatchEnd::Stopped);
        assert_eq!(host.measured, Vec::<String>::new());
    }

    #[test]
    fn progress_counts_every_photo() {
        let mut host = FakeHost::with(series(1, 3));
        Pass::default().run(&mut host);
        let done: Vec<usize> = host.progress.iter().map(|p| p.done).collect();
        assert_eq!(done, [0, 1, 2, 3, 3]);
        assert!(host.progress.iter().all(|p| p.total == 3));
    }

    #[test]
    fn the_priority_series_goes_first() {
        let mut host = FakeHost::with(series(3, 2));
        if let Some(snapshot) = host.snapshot.as_mut() {
            snapshot.priority = Some(PathBuf::from("/g/s2p1.jpg"));
        }
        Pass::default().run(&mut host);
        assert_eq!(host.measured[..2], ["s2p0", "s2p1"]);
        assert_eq!(host.measured[2..], ["s0p0", "s0p1", "s1p0", "s1p1"]);
    }

    #[test]
    fn a_priority_asked_mid_batch_is_measured_next() {
        let mut host = FakeHost::with(series(3, 2));
        host.after_measure = Some(Box::new(|snapshot, measured| {
            if measured == 1
                && let Some(snapshot) = snapshot.as_mut()
            {
                snapshot.priority = Some(PathBuf::from("/g/s2p0.jpg"));
            }
        }));
        // The host says so with a replan before the second photo.
        host.interrupts =
            VecDeque::from([Interrupt::Continue, Interrupt::Continue, Interrupt::Replan]);

        assert_eq!(Pass::default().run(&mut host), BatchEnd::Done);

        assert_eq!(
            host.measured,
            ["s0p0", "s2p0", "s2p1", "s0p1", "s1p0", "s1p1"]
        );
    }

    #[test]
    fn a_change_of_series_mid_pass_is_followed() {
        let mut host = FakeHost::with(series(2, 2));
        // After the first photo, a larger gap joins a third series.
        host.after_measure = Some(Box::new(|snapshot, measured| {
            if measured == 1 {
                *snapshot = Some(Snapshot {
                    series: series(3, 2),
                    priority: None,
                });
            }
        }));
        host.interrupts =
            VecDeque::from([Interrupt::Continue, Interrupt::Continue, Interrupt::Replan]);

        Pass::default().run(&mut host);

        assert_eq!(host.measured.len(), 6);
        assert_eq!(host.progress.last(), Some(&Progress { done: 6, total: 6 }));
    }

    #[test]
    fn unreadable_photos_are_not_stored_nor_measured_again() {
        let mut host = FakeHost::with(series(1, 3));
        host.unreadable.insert("s0p1".to_owned());
        let mut pass = Pass::default();

        assert_eq!(pass.run(&mut host), BatchEnd::Done);
        assert_eq!(pass.run(&mut host), BatchEnd::Done);

        assert_eq!(host.measured, ["s0p0", "s0p1", "s0p2"]);
        assert!(!host.stored.contains_key(Path::new("/g/s0p1.jpg")));
        assert_eq!(
            pass.unstored().get(Path::new("/g/s0p1.jpg")),
            Some(&Measurement::Unjudged)
        );
    }

    #[test]
    fn photos_without_modification_time_are_kept_in_memory() {
        let mut undated = series(1, 2);
        undated = SeriesPhotos::from(vec![
            undated
                .photos()
                .cloned()
                .map(|mut p| {
                    p.modified = None;
                    p
                })
                .collect(),
        ]);
        let mut host = FakeHost::with(undated);
        let mut pass = Pass::default();

        pass.run(&mut host);
        pass.run(&mut host);

        assert_eq!(host.measured.len(), 2);
        assert!(host.stored.is_empty());
        assert_eq!(pass.unstored().len(), 2);
    }

    #[test]
    fn a_failed_store_keeps_the_results_in_memory() {
        let mut host = FakeHost::with(series(1, 2));
        host.store_fails = true;
        let mut pass = Pass::default();

        assert_eq!(pass.run(&mut host), BatchEnd::Done);

        assert_eq!(host.measured.len(), 2);
        assert_eq!(pass.unstored().len(), 2);
    }
}
