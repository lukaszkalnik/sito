// Test helpers may panic freely.
#![allow(clippy::unwrap_used)]

//! The analysis pass over real photos (`fixtures/sharpness/`): series of a
//! sample photo with copies blurred by known amounts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use sito_core::analysis::{
    BatchEnd, Interrupt, Measurement, Pass, PassHost, Progress, SeriesPhotos, Snapshot, Unreadable,
    measure,
};
use sito_core::focus::{FocusMark, FocusSettings, Widths, focus_marks};
use sito_core::photo_cache::PhotoCache;
use sito_core::series::{DEFAULT_MAX_GAP, Grouping, Pins};
use sito_core::timeline::{Photo, build_timeline};

/// The default drop threshold: a photo at least this much wider than the
/// sharpest of its series is clearly less sharp.
const DROP: f32 = 1.35;

/// Photos within this of the sharpest count as equally sharp.
const TIE: f32 = 1.05;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sharpness")
}

/// A host measuring for real and storing into a photo cache in memory.
struct Host {
    snapshot: Snapshot,
    cache: PhotoCache,
    measured: usize,
    last: Option<Progress>,
}

impl PassHost for Host {
    fn snapshot(&mut self) -> Option<Snapshot> {
        Some(self.snapshot.clone())
    }

    fn stored(&mut self, photos: &[&Photo]) -> Vec<bool> {
        let stored = self.cache.measurements(photos).unwrap();
        stored.iter().map(Option::is_some).collect()
    }

    fn measure(&mut self, photo: &Photo) -> Result<Measurement, Unreadable> {
        self.measured += 1;
        measure(&photo.path)
    }

    fn store(&mut self, results: &[(&Photo, Measurement)]) -> bool {
        self.cache.store_measurements(results).is_ok()
    }

    fn progress(&mut self, progress: Progress) {
        self.last = Some(progress);
    }

    fn interrupt(&mut self) -> Interrupt {
        Interrupt::Continue
    }
}

/// The fixtures scanned and grouped at the default gap, with a host over an
/// empty cache.
fn host() -> Host {
    let timeline = build_timeline(&fixtures(), |_| {}).unwrap();
    let removed = vec![false; timeline.photos.len()];
    let grouping = Grouping::new(
        &timeline.photos,
        &removed,
        DEFAULT_MAX_GAP,
        &Pins::default(),
    );
    Host {
        snapshot: Snapshot {
            series: SeriesPhotos::new(&grouping, &timeline.photos),
            priority: None,
        },
        cache: PhotoCache::open_in_memory().unwrap(),
        measured: 0,
        last: None,
    }
}

/// The scene of a fixture (`astronaut` of `astronaut_3-sigma2.jpg`) and its
/// copy (`3-sigma2`).
fn scene_and_copy(path: &Path) -> (String, String) {
    let stem = path.file_stem().unwrap().to_str().unwrap();
    let (scene, copy) = stem.split_once('_').unwrap();
    (scene.to_owned(), copy.to_owned())
}

/// Each photo's width relative to the narrowest of its series, by scene
/// and copy, from the widths the pass stored.
fn relative_widths(host: &Host) -> HashMap<String, HashMap<String, f32>> {
    let photos: Vec<&Photo> = host.snapshot.series.photos().collect();
    let stored = host.cache.measurements(&photos).unwrap();
    let mut widths: HashMap<String, HashMap<String, f32>> = HashMap::new();
    for (photo, measurement) in photos.iter().zip(stored) {
        let width = measurement.unwrap().width().unwrap().pixels();
        let (scene, copy) = scene_and_copy(&photo.path);
        widths.entry(scene).or_default().insert(copy, width);
    }
    for series in widths.values_mut() {
        let narrowest = series.values().copied().fold(f32::INFINITY, f32::min);
        for width in series.values_mut() {
            *width /= narrowest;
        }
    }
    widths
}

#[test]
fn every_fixture_series_is_found_and_measured() {
    let mut host = host();

    assert_eq!(Pass::default().run(&mut host), BatchEnd::Done);

    assert_eq!(host.snapshot.series.len(), 17);
    assert_eq!(host.measured, 17);
    assert_eq!(
        host.last,
        Some(Progress {
            done: 17,
            total: 17
        })
    );
    let widths = relative_widths(&host);
    let mut sizes: Vec<(String, usize)> = widths
        .iter()
        .map(|(scene, series)| (scene.clone(), series.len()))
        .collect();
    sizes.sort();
    assert_eq!(
        sizes,
        [
            ("astronaut".to_owned(), 7),
            ("coffee".to_owned(), 7),
            ("rocket".to_owned(), 3)
        ]
    );
}

#[test]
fn the_original_is_sharpest_and_strong_blur_clearly_less_sharp() {
    let mut host = host();
    Pass::default().run(&mut host);
    let widths = relative_widths(&host);

    for scene in ["astronaut", "coffee"] {
        let series = &widths[scene];
        assert!(series["0-original"] < TIE, "{scene}: {series:?}");
        // Noise neither makes a photo look sharper nor less sharp.
        assert!(series["6-noisy"] < TIE, "{scene}: {series:?}");
        for blurred in ["3-sigma2", "4-sigma4", "5-motion"] {
            assert!(series[blurred] >= DROP, "{scene} {blurred}: {series:?}");
        }
        for slight in ["1-sigma0.5", "2-sigma1"] {
            assert!(series[slight] < DROP, "{scene} {slight}: {series:?}");
        }
        assert!(series["4-sigma4"] > series["3-sigma2"]);
        assert!(series["3-sigma2"] > series["2-sigma1"]);
        assert!(series["2-sigma1"] > series["1-sigma0.5"]);
    }
}

#[test]
fn a_series_of_slightly_blurred_copies_has_no_clearly_less_sharp_photo() {
    let mut host = host();
    Pass::default().run(&mut host);

    let rocket = &relative_widths(&host)["rocket"];

    assert!(rocket.values().all(|&width| width < DROP), "{rocket:?}");
}

#[test]
fn a_pass_over_a_measured_folder_measures_nothing_again() {
    let mut host = host();
    Pass::default().run(&mut host);
    host.measured = 0;

    assert_eq!(Pass::default().run(&mut host), BatchEnd::Done);

    assert_eq!(host.measured, 0);
    assert_eq!(
        host.last,
        Some(Progress {
            done: 17,
            total: 17
        })
    );
}

/// The focus marks of the fixtures at the default gap, from the widths the
/// pass stored, by scene: the copies marked sharpest and less sharp.
fn marks(host: &Host) -> HashMap<String, (Vec<String>, Vec<String>)> {
    let timeline = build_timeline(&fixtures(), |_| {}).unwrap();
    let removed = vec![false; timeline.photos.len()];
    let grouping = Grouping::new(
        &timeline.photos,
        &removed,
        DEFAULT_MAX_GAP,
        &Pins::default(),
    );
    let photos: Vec<&Photo> = timeline.photos.iter().collect();
    let stored = host.cache.measurements(&photos).unwrap();
    let widths: Widths = stored
        .iter()
        .enumerate()
        .filter_map(|(position, m)| Some((position, (*m)?.width()?)))
        .collect();
    let marks = focus_marks(&grouping, &widths, FocusSettings::default());
    let mut by_scene: HashMap<String, (Vec<String>, Vec<String>)> = HashMap::new();
    for (position, photo) in timeline.photos.iter().enumerate() {
        let (scene, copy) = scene_and_copy(&photo.path);
        let entry = by_scene.entry(scene).or_default();
        match marks.get(position) {
            Some(FocusMark::Sharpest) => entry.0.push(copy),
            Some(FocusMark::LessSharp) => entry.1.push(copy),
            None => {}
        }
    }
    for (sharpest, less_sharp) in by_scene.values_mut() {
        sharpest.sort();
        less_sharp.sort();
    }
    by_scene
}

#[test]
fn the_marks_show_the_original_sharpest_and_strong_blur_less_sharp() {
    let mut host = host();
    Pass::default().run(&mut host);

    let marks = marks(&host);

    for scene in ["astronaut", "coffee"] {
        let (sharpest, less_sharp) = &marks[scene];
        // The noisy copy ties with the original; the copy at σ 0.5 lies
        // around the tie tolerance (1.04–1.10), so it may tie too.
        let mut ties = sharpest.clone();
        ties.retain(|copy| copy != "1-sigma0.5");
        assert_eq!(ties, ["0-original", "6-noisy"], "{scene}");
        assert_eq!(less_sharp, &["3-sigma2", "4-sigma4", "5-motion"], "{scene}");
    }
    assert_eq!(marks["rocket"], (Vec::new(), Vec::new()));
}
