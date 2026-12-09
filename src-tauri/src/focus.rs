//! Focus marks of the shown folder: which photos of each series are the
//! sharpest and which are clearly less sharp, from the measured edge widths
//! (stored in the photo cache, or kept by the analysis pass when they could
//! not be stored).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use sito_core::analysis::Measurement;
use sito_core::focus::{DROP_SETTING, FocusMark, FocusSettings, Widths, focus_marks};
use sito_core::series::{DEFAULT_MAX_GAP, Grouping};
use sito_core::timeline::Photo;
use tauri::{AppHandle, Manager};

use crate::analysis::AnalysisState;
use crate::error::{CommandError, off_main_thread};
use crate::reject::Actions;
use crate::scan::photo_cache::PhotoCacheState;
use crate::scan::state::AppState;
use crate::series::cached_series;

/// How often the marks are worked out again when the timeline changes
/// while they are (rare); after that none are sent until the next ask.
const ATTEMPTS: usize = 3;

/// The marks as sent to the UI: timeline ids, ascending.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusMarksDto {
    /// Photos marked „Najostrzejsze”.
    sharpest: Vec<usize>,
    /// Photos marked „Mniej ostre”.
    less_sharp: Vec<usize>,
}

/// The focus marks of scan `scan_id` with series at most `max_gap_seconds`
/// apart (`None`: the default gap); none for a scan no longer shown.
#[tauri::command]
pub async fn get_focus_marks(
    scan_id: u64,
    max_gap_seconds: Option<u32>,
    app: AppHandle,
) -> Result<FocusMarksDto, CommandError> {
    let max_gap = max_gap_seconds.map_or(DEFAULT_MAX_GAP, |s| Duration::from_secs(s.into()));
    off_main_thread(move || {
        let sources = Sources {
            scans: &app.state::<AppState>(),
            cache: &app.state::<PhotoCacheState>(),
            unstored: app.state::<AnalysisState>().unstored(scan_id),
            settings: settings(&app),
        };
        marks_of(&sources, scan_id, max_gap)
    })
    .await
}

/// The drop threshold the user set, or the default.
fn settings(app: &AppHandle) -> FocusSettings {
    let actions = app.state::<Actions>().inner().lock();
    let value = actions
        .opened_log()
        .and_then(|log| {
            log.setting(DROP_SETTING)
                .map_err(|err| log::warn!("{err}"))
                .ok()
        })
        .flatten();
    FocusSettings::from_setting(value.as_deref())
}

/// What the marks are worked out from.
struct Sources<'a> {
    scans: &'a AppState,
    cache: &'a PhotoCacheState,
    /// Measurements of the scan the pass could not store.
    unstored: HashMap<PathBuf, Measurement>,
    settings: FocusSettings,
}

/// The photos of the series of a grouping, with their positions, as they
/// were at the scan's `revision`.
struct Members {
    revision: u64,
    photos: Vec<(usize, Photo)>,
}

fn marks_of(sources: &Sources, scan_id: u64, max_gap: Duration) -> FocusMarksDto {
    for _ in 0..ATTEMPTS {
        let Some(grouping) = cached_series(sources.scans, max_gap) else {
            return FocusMarksDto::default();
        };
        let Some(members) = members(sources.scans, scan_id, max_gap, &grouping) else {
            return FocusMarksDto::default();
        };
        let widths = widths(sources, &members.photos);
        let marks = focus_marks(&grouping, &widths, sources.settings);
        // The timeline may have changed while the widths were read (the
        // scan is not held meanwhile, so thumbnails are not held up).
        if let Some(dto) = to_ids(sources.scans, scan_id, members.revision, |mark| {
            marks.positions(mark)
        }) {
            return dto;
        }
    }
    FocusMarksDto::default()
}

/// The series members of `grouping`, if it is still the grouping of scan
/// `scan_id` at `max_gap`.
fn members(
    scans: &AppState,
    scan_id: u64,
    max_gap: Duration,
    grouping: &Arc<Grouping>,
) -> Option<Members> {
    let scan = scans.scan();
    let scan = scan.as_ref().filter(|scan| scan.id == scan_id)?;
    let current = scan
        .cached_series(max_gap)
        .is_some_and(|cached| Arc::ptr_eq(&cached, grouping));
    if !current {
        return None;
    }
    let photos = grouping
        .series
        .iter()
        .filter(|series| series.members.len() >= 2)
        .flat_map(|series| &series.members)
        .filter_map(|&position| Some((position, scan.entry_at(position)?.1.clone())))
        .collect();
    Some(Members {
        revision: scan.revision(),
        photos,
    })
}

/// The judged widths of `photos` by position.
fn widths(sources: &Sources, photos: &[(usize, Photo)]) -> Widths {
    let refs: Vec<&Photo> = photos.iter().map(|(_, photo)| photo).collect();
    let stored = sources
        .cache
        .measurements(&refs)
        .unwrap_or_else(|| vec![None; refs.len()]);
    photos
        .iter()
        .zip(stored)
        .filter_map(|((position, photo), stored)| {
            let measurement = stored.or_else(|| sources.unstored.get(&photo.path).copied())?;
            Some((*position, measurement.width()?))
        })
        .collect()
}

/// The marks given by `positions` as ids of scan `scan_id`; `None` when
/// its timeline is no longer at `revision`.
fn to_ids(
    scans: &AppState,
    scan_id: u64,
    revision: u64,
    positions: impl Fn(FocusMark) -> Vec<usize>,
) -> Option<FocusMarksDto> {
    let scan = scans.scan();
    let scan = scan.as_ref().filter(|scan| scan.id == scan_id)?;
    if scan.revision() != revision {
        return None;
    }
    let ids = |mark| {
        let mut ids: Vec<usize> = positions(mark)
            .into_iter()
            .filter_map(|position| Some(scan.entry_at(position)?.0))
            .collect();
        ids.sort_unstable();
        ids
    };
    Some(FocusMarksDto {
        sharpest: ids(FocusMark::Sharpest),
        less_sharp: ids(FocusMark::LessSharp),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use sito_core::analysis::EdgeWidth;
    use sito_core::timeline::build_timeline;

    use super::*;

    /// App state with a scan of the EXIF fixtures (two of them form a
    /// series at the default gap, none at a gap of one second).
    struct World {
        scans: AppState,
        scan_id: u64,
        cache: PhotoCacheState,
        _dir: tempfile::TempDir,
    }

    impl World {
        fn new() -> Self {
            let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/exif");
            let scans = AppState::default();
            let scan_id = scans.open(build_timeline(&fixtures, |_| {}).unwrap());
            let dir = tempfile::tempdir().unwrap();
            Self {
                scans,
                scan_id,
                cache: PhotoCacheState::open(&dir.path().join("photos.db")),
                _dir: dir,
            }
        }

        fn sources(&self, unstored: HashMap<PathBuf, Measurement>) -> Sources<'_> {
            Sources {
                scans: &self.scans,
                cache: &self.cache,
                unstored,
                settings: FocusSettings::default(),
            }
        }

        /// The ids and photos of the series at the default gap, newest first.
        fn series(&self) -> Vec<(usize, Photo)> {
            let grouping = cached_series(&self.scans, DEFAULT_MAX_GAP).unwrap();
            let scan = self.scans.scan();
            let scan = scan.as_ref().unwrap();
            grouping.series[0]
                .members
                .iter()
                .map(|&position| {
                    let (id, photo) = scan.entry_at(position).unwrap();
                    (id, photo.clone())
                })
                .collect()
        }

        fn store(&self, photo: &Photo, hundredths: u16) {
            let width = Measurement::Judged(EdgeWidth::from(hundredths));
            assert!(self.cache.store_measurements(&[(photo, width)]));
        }
    }

    fn marks(sharpest: &[usize], less_sharp: &[usize]) -> FocusMarksDto {
        FocusMarksDto {
            sharpest: sharpest.to_vec(),
            less_sharp: less_sharp.to_vec(),
        }
    }

    #[test]
    fn marks_serialize_in_camel_case() {
        assert_eq!(
            serde_json::to_value(marks(&[1], &[2, 3])).unwrap(),
            json!({ "sharpest": [1], "lessSharp": [2, 3] })
        );
    }

    #[test]
    fn marks_come_from_the_stored_widths() {
        let world = World::new();
        let series = world.series();
        world.store(&series[0].1, 300);
        world.store(&series[1].1, 150);

        let found = marks_of(
            &world.sources(HashMap::new()),
            world.scan_id,
            DEFAULT_MAX_GAP,
        );

        assert_eq!(found, marks(&[series[1].0], &[series[0].0]));
    }

    #[test]
    fn nothing_measured_gives_no_marks() {
        let world = World::new();
        let found = marks_of(
            &world.sources(HashMap::new()),
            world.scan_id,
            DEFAULT_MAX_GAP,
        );
        assert_eq!(found, FocusMarksDto::default());
    }

    #[test]
    fn a_scan_not_current_has_no_marks() {
        let world = World::new();
        let series = world.series();
        world.store(&series[0].1, 300);
        world.store(&series[1].1, 150);

        let found = marks_of(
            &world.sources(HashMap::new()),
            world.scan_id + 1,
            DEFAULT_MAX_GAP,
        );

        assert_eq!(found, FocusMarksDto::default());
    }

    #[test]
    fn marks_for_another_gap_come_from_the_cached_widths() {
        let world = World::new();
        let series = world.series();
        world.store(&series[0].1, 300);
        world.store(&series[1].1, 150);
        let sources = world.sources(HashMap::new());

        let tiny = marks_of(&sources, world.scan_id, Duration::from_secs(1));
        let back = marks_of(&sources, world.scan_id, DEFAULT_MAX_GAP);

        assert_eq!(tiny, FocusMarksDto::default());
        assert_eq!(back, marks(&[series[1].0], &[series[0].0]));
    }

    #[test]
    fn widths_the_pass_could_not_store_count_too() {
        let world = World::new();
        let series = world.series();
        world.store(&series[0].1, 150);
        let unstored = HashMap::from([(
            series[1].1.path.clone(),
            Measurement::Judged(EdgeWidth::from(400)),
        )]);

        let found = marks_of(&world.sources(unstored), world.scan_id, DEFAULT_MAX_GAP);

        assert_eq!(found, marks(&[series[0].0], &[series[1].0]));
    }

    #[test]
    fn an_unjudged_photo_leaves_its_series_unmarked() {
        let world = World::new();
        let series = world.series();
        world.store(&series[0].1, 150);
        assert!(
            world
                .cache
                .store_measurements(&[(&series[1].1, Measurement::Unjudged)])
        );

        let found = marks_of(
            &world.sources(HashMap::new()),
            world.scan_id,
            DEFAULT_MAX_GAP,
        );

        assert_eq!(found, FocusMarksDto::default());
    }
}
