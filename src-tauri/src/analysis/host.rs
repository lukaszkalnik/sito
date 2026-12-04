//! What the analysis pass of the shown folder works with: its series at the
//! gap the windows use, the photo cache, the measure, and when to stop.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use sito_core::analysis::{Interrupt, Measurement, PassHost, Progress, Snapshot, Unreadable};
use sito_core::analysis::{SeriesPhotos, measure};
use sito_core::series::Grouping;
use sito_core::timeline::Photo;

use super::{AnalysisProgressDto, AnalysisState, Ready};
use crate::cache_settings::gate::CacheGate;
use crate::scan::photo_cache::PhotoCacheState;
use crate::scan::state::{AppState, Scan};
use crate::series::cached_series;
use crate::throttle::Throttle;

/// How often at most the progress is sent; the pass reports it after every
/// photo.
const PROGRESS_EVERY: Duration = Duration::from_secs(1);

/// How often at most the windows are told that marks may have changed:
/// each time they load the marks again.
const MARKS_EVERY: Duration = Duration::from_secs(2);

/// How often the pass looks again while thumbnails are being rendered.
const THUMBNAILS_POLL: Duration = Duration::from_millis(100);

/// What the pass tells the windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// See [`super::ANALYSIS_PROGRESS`].
    Progress(AnalysisProgressDto),
    /// See [`super::FOCUS_MARKS_CHANGED`]: the scan id.
    MarksChanged(u64),
}

/// The app's state the pass reads and writes.
pub struct Services<'a> {
    /// The shown folder.
    pub scans: &'a AppState,
    /// Where measurements are stored.
    pub cache: &'a PhotoCacheState,
    /// The gap, the priority and wake-ups.
    pub control: &'a AnalysisState,
    /// Says when the cache is about to move or be emptied.
    pub gate: &'a CacheGate,
    /// Whether no thumbnail waits to be rendered: the pass gives way to them.
    pub thumbnails_idle: &'a dyn Fn() -> bool,
}

/// The [`PassHost`] of the folder `ready`.
pub struct Host<'a> {
    services: Services<'a>,
    ready: Ready,
    emit: &'a mut dyn FnMut(Event),
    progress_throttle: Throttle,
    marks_throttle: Throttle,
    /// Measurements stored since the windows were last told.
    unannounced: bool,
    /// Whether progress was sent yet: the first is sent at once, so the
    /// note shows before the first photos are measured.
    progress_sent: bool,
}

impl<'a> Host<'a> {
    /// A host for the pass over `ready`, sending its events to `emit`.
    pub fn new(services: Services<'a>, ready: Ready, emit: &'a mut dyn FnMut(Event)) -> Self {
        let now = Instant::now();
        Self {
            services,
            ready,
            emit,
            progress_throttle: Throttle::new(PROGRESS_EVERY, now),
            marks_throttle: Throttle::new(MARKS_EVERY, now),
            unannounced: false,
            progress_sent: false,
        }
    }

    /// Tells the windows about measurements not announced yet; called once
    /// the pass ends.
    pub fn finish(&mut self) {
        if std::mem::take(&mut self.unannounced) {
            (self.emit)(Event::MarksChanged(self.ready.scan_id));
        }
    }

    /// Whether the pass must stop: another folder or refresh, or the cache
    /// about to move or be emptied.
    fn must_stop(&self) -> bool {
        let scans = self.services.scans;
        !scans.is_current(self.ready.scan_id)
            || !scans.is_latest(self.ready.generation)
            || self.services.gate.is_closing()
    }

    /// The snapshot of the ready scan from `grouping`, if that is still the
    /// scan's grouping for `gap`.
    fn found(&self, grouping: &Arc<Grouping>, gap: Duration) -> Found {
        let scan = self.services.scans.scan();
        let Some(scan) = scan.as_ref().filter(|scan| scan.id == self.ready.scan_id) else {
            return Found::Gone;
        };
        let current = scan
            .cached_series(gap)
            .is_some_and(|cached| Arc::ptr_eq(&cached, grouping));
        if !current {
            return Found::Outdated;
        }
        Found::Snapshot(Snapshot {
            series: SeriesPhotos::new(grouping, &scan.timeline.photos),
            priority: self.priority_path(scan),
        })
    }

    fn priority_path(&self, scan: &Scan) -> Option<std::path::PathBuf> {
        let id = self.services.control.priority()?;
        scan.photo(id).map(|photo| photo.path.clone())
    }
}

/// What the series of the ready scan are.
enum Found {
    /// The scan is no longer shown.
    Gone,
    /// The timeline changed while they were found.
    Outdated,
    /// The series photos.
    Snapshot(Snapshot),
}

impl PassHost for Host<'_> {
    fn snapshot(&mut self) -> Option<Snapshot> {
        let gap = self.services.control.gap();
        // The series are found outside the scan's lock; a change meanwhile
        // (rare) makes them out of date, so they are found again.
        loop {
            let grouping = cached_series(self.services.scans, gap)?;
            match self.found(&grouping, gap) {
                Found::Snapshot(snapshot) => return Some(snapshot),
                Found::Gone => return None,
                Found::Outdated if self.must_stop() => return None,
                Found::Outdated => {}
            }
        }
    }

    fn stored(&mut self, photos: &[&Photo]) -> Vec<bool> {
        self.services.cache.measurements(photos).map_or_else(
            || vec![false; photos.len()],
            |stored| stored.iter().map(Option::is_some).collect(),
        )
    }

    fn measure(&mut self, photo: &Photo) -> Result<Measurement, Unreadable> {
        measure(&photo.path).inspect_err(|err| log::warn!("{err}"))
    }

    fn store(&mut self, results: &[(&Photo, Measurement)]) -> bool {
        let stored = self.services.cache.store_measurements(results);
        self.unannounced = true;
        if self.marks_throttle.is_due(Instant::now()) {
            self.finish();
        }
        stored
    }

    fn progress(&mut self, progress: Progress) {
        let due = self.progress_throttle.is_due(Instant::now());
        if !std::mem::replace(&mut self.progress_sent, true)
            || progress.done == progress.total
            || due
        {
            (self.emit)(Event::Progress(AnalysisProgressDto {
                scan_id: self.ready.scan_id,
                done: progress.done,
                total: progress.total,
            }));
        }
    }

    /// Stops or replans as needed, and waits while thumbnails are being
    /// rendered: the grid's thumbnails come first.
    fn interrupt(&mut self) -> Interrupt {
        loop {
            if self.must_stop() {
                return Interrupt::Stop;
            }
            if self.services.control.take_change() {
                return Interrupt::Replan;
            }
            if (self.services.thumbnails_idle)() {
                return Interrupt::Continue;
            }
            thread::sleep(THUMBNAILS_POLL);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::PathBuf;

    use sito_core::analysis::{BatchEnd, Pass};
    use sito_core::series::DEFAULT_MAX_GAP;
    use sito_core::timeline::build_timeline;

    use super::*;

    /// App state with a scan of the EXIF fixtures (two of them form a
    /// series at the default gap), and its id.
    fn scanned() -> (AppState, u64) {
        let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/exif");
        let state = AppState::default();
        let id = state.open(build_timeline(&fixtures, |_| {}).unwrap());
        (state, id)
    }

    struct World {
        scans: AppState,
        scan_id: u64,
        cache: PhotoCacheState,
        control: AnalysisState,
        gate: CacheGate,
        dir: tempfile::TempDir,
    }

    impl World {
        fn new() -> Self {
            let (scans, scan_id) = scanned();
            let dir = tempfile::tempdir().unwrap();
            Self {
                scans,
                scan_id,
                cache: PhotoCacheState::open(&dir.path().join("photos.db")),
                control: AnalysisState::default(),
                gate: CacheGate::default(),
                dir,
            }
        }

        fn ready(&self) -> Ready {
            Ready {
                scan_id: self.scan_id,
                generation: self.scans.latest_generation(),
            }
        }

        fn services<'a>(&'a self, idle: &'a dyn Fn() -> bool) -> Services<'a> {
            Services {
                scans: &self.scans,
                cache: &self.cache,
                control: &self.control,
                gate: &self.gate,
                thumbnails_idle: idle,
            }
        }

        fn series_photo_ids(&self) -> Vec<usize> {
            let grouping = cached_series(&self.scans, DEFAULT_MAX_GAP).unwrap();
            let scan = self.scans.scan();
            let scan = scan.as_ref().unwrap();
            grouping.series[0]
                .members
                .iter()
                .map(|&position| scan.entry_at(position).unwrap().0)
                .collect()
        }
    }

    fn always_idle() -> bool {
        true
    }

    fn names(snapshot: &Snapshot) -> Vec<String> {
        snapshot
            .series
            .photos()
            .map(|p| p.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn the_snapshot_holds_the_series_photos_at_the_gap_in_use() {
        let world = World::new();
        let mut events = |_| {};
        let mut host = Host::new(world.services(&always_idle), world.ready(), &mut events);

        let snapshot = host.snapshot().unwrap();
        assert_eq!(
            names(&snapshot),
            [
                "pixel_2024-06-01_12-00-05.jpg",
                "pixel_2024-06-01_12-00-00.jpg"
            ]
        );
        assert_eq!(snapshot.priority, None);

        world.control.set_gap(Duration::from_secs(1));
        assert!(host.snapshot().unwrap().series.is_empty());
    }

    #[test]
    fn the_priority_is_the_path_of_the_photo_asked_for() {
        let world = World::new();
        let id = world.series_photo_ids()[1];
        world.control.prioritize(id);
        let mut events = |_| {};
        let mut host = Host::new(world.services(&always_idle), world.ready(), &mut events);

        let priority = host.snapshot().unwrap().priority.unwrap();

        assert_eq!(
            priority.file_name().unwrap(),
            "pixel_2024-06-01_12-00-00.jpg"
        );
    }

    #[test]
    fn a_scan_no_longer_shown_has_no_snapshot_and_stops() {
        let world = World::new();
        let ready = world.ready();
        world
            .scans
            .open(build_timeline(world.dir.path(), |_| {}).unwrap());
        let mut events = |_| {};
        let mut host = Host::new(world.services(&always_idle), ready, &mut events);

        assert!(host.snapshot().is_none());
        assert_eq!(host.interrupt(), Interrupt::Stop);
    }

    #[test]
    fn a_refresh_stops_the_pass() {
        let world = World::new();
        let ready = world.ready();
        world.scans.begin_refresh();
        let mut events = |_| {};
        let mut host = Host::new(world.services(&always_idle), ready, &mut events);

        assert_eq!(host.interrupt(), Interrupt::Stop);
    }

    #[test]
    fn the_cache_about_to_move_stops_the_pass() {
        let world = World::new();
        let whole = world.gate.exclusive().unwrap();
        let mut events = |_| {};
        let mut host = Host::new(world.services(&always_idle), world.ready(), &mut events);

        assert_eq!(host.interrupt(), Interrupt::Stop);
        drop(whole);
        assert_eq!(host.interrupt(), Interrupt::Continue);
    }

    #[test]
    fn a_wake_up_makes_the_pass_replan_once() {
        let world = World::new();
        let mut events = |_| {};
        let mut host = Host::new(world.services(&always_idle), world.ready(), &mut events);

        world.control.wake();

        assert_eq!(host.interrupt(), Interrupt::Replan);
        assert_eq!(host.interrupt(), Interrupt::Continue);
    }

    #[test]
    fn the_pass_waits_while_thumbnails_are_rendered() {
        let world = World::new();
        let asked = Cell::new(0);
        let idle = || {
            asked.set(asked.get() + 1);
            asked.get() > 1
        };
        let mut events = |_| {};
        let mut host = Host::new(world.services(&idle), world.ready(), &mut events);

        assert_eq!(host.interrupt(), Interrupt::Continue);
        assert_eq!(asked.get(), 2);
    }

    #[test]
    fn a_pass_stores_the_series_photos_and_tells_the_windows() {
        let world = World::new();
        let mut sent = Vec::new();
        {
            let mut events = |event| sent.push(event);
            let mut host = Host::new(world.services(&always_idle), world.ready(), &mut events);
            assert_eq!(Pass::default().run(&mut host), BatchEnd::Done);
            host.finish();
        }

        let scan_id = world.scan_id;
        assert_eq!(
            sent.first(),
            Some(&Event::Progress(AnalysisProgressDto {
                scan_id,
                done: 0,
                total: 2
            }))
        );
        assert!(sent.contains(&Event::Progress(AnalysisProgressDto {
            scan_id,
            done: 2,
            total: 2
        })));
        assert_eq!(sent.last(), Some(&Event::MarksChanged(scan_id)));
        // The fixtures are too small to judge, which counts as measured.
        let series = {
            let mut events = |_| {};
            Host::new(world.services(&always_idle), world.ready(), &mut events)
                .snapshot()
                .unwrap()
                .series
        };
        let photos: Vec<&Photo> = series.photos().collect();
        assert_eq!(
            world.cache.measurements(&photos).unwrap(),
            [Some(Measurement::Unjudged), Some(Measurement::Unjudged)]
        );
    }
}
