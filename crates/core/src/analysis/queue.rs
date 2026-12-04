//! Which photos the analysis pass measures, and in what order: the photos
//! of series (at the gap in use, with the user's edits) that are not
//! rejected and not measured yet, newest series first.
//!
//! The queue is worked out again from the current series before every
//! batch, so a change of gap, an edit, a refresh or an undo changes what is
//! measured next without being tracked here.

use std::path::Path;

use crate::series::Grouping;
use crate::timeline::Photo;

/// The photos worth measuring, by series: the series of a [`Grouping`] that
/// still show at least two photos, newest series first, each with its
/// photos newest first. A series showing one photo has nothing to compare
/// it with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SeriesPhotos(Vec<Vec<Photo>>);

impl SeriesPhotos {
    /// The series of `grouping`, whose members are positions in `photos`
    /// (the photos left on the timeline, rejected ones taken out).
    #[must_use]
    pub fn new(grouping: &Grouping, photos: &[Photo]) -> Self {
        Self(
            grouping
                .series
                .iter()
                .map(|series| {
                    series
                        .members
                        .iter()
                        .filter_map(|&position| photos.get(position).cloned())
                        .collect::<Vec<Photo>>()
                })
                .filter(|members| members.len() >= 2)
                .collect(),
        )
    }

    /// Every photo of every series, newest series first.
    pub fn photos(&self) -> impl Iterator<Item = &Photo> {
        self.0.iter().flatten()
    }

    /// How many photos the series hold together.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.iter().map(Vec::len).sum()
    }

    /// Whether there is no series to measure.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The photos still to measure (those `measured` says `false` for), in
    /// the order to measure them: the series holding the photo at
    /// `priority` first (the one the viewer shows), then the others newest
    /// first; within a series newest first.
    #[must_use]
    pub fn pending(
        &self,
        measured: impl Fn(&Photo) -> bool,
        priority: Option<&Path>,
    ) -> Vec<&Photo> {
        let holds_priority = |series: &&Vec<Photo>| {
            priority.is_some_and(|path| series.iter().any(|p| p.path == path))
        };
        let first = self.0.iter().filter(holds_priority);
        let rest = self.0.iter().filter(|series| !holds_priority(series));
        first
            .chain(rest)
            .flatten()
            .filter(|photo| !measured(photo))
            .collect()
    }
}

impl From<Vec<Vec<Photo>>> for SeriesPhotos {
    fn from(series: Vec<Vec<Photo>>) -> Self {
        Self(series.into_iter().filter(|s| s.len() >= 2).collect())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::PathBuf;
    use std::time::Duration;

    use chrono::{NaiveDate, NaiveDateTime};

    use super::*;
    use crate::metadata::Orientation;
    use crate::series::{Pin, Pins};
    use crate::timeline::{ExifInfo, TimeSource};

    /// A photo named `name`, taken `seconds` before noon (so the list built
    /// in ascending `seconds` is newest first).
    fn photo(name: &str, seconds: i64) -> Photo {
        Photo {
            path: PathBuf::from(format!("/g/{name}.jpg")),
            size: 1,
            modified: None,
            taken_at: noon() - chrono::Duration::seconds(seconds),
            time_source: TimeSource::Exif,
            exif: ExifInfo::Read {
                orientation: Orientation::NORMAL,
                camera: Some("Pixel 8".to_owned()),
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

    /// Two series (a1–a2 at noon, b1–b3 a minute earlier), a single photo
    /// between them, and c1, c2 30 s apart (a series only at a larger gap).
    fn timeline() -> Vec<Photo> {
        vec![
            photo("a1", 0),
            photo("a2", 2),
            photo("single", 30),
            photo("b1", 60),
            photo("b2", 62),
            photo("b3", 64),
            photo("c1", 200),
            photo("c2", 230),
        ]
    }

    fn series_photos(all: &[Photo], removed: &[bool], gap: u64, pins: &Pins) -> SeriesPhotos {
        let grouping = Grouping::new(all, removed, Duration::from_secs(gap), pins);
        let left: Vec<Photo> = all
            .iter()
            .zip(removed)
            .filter(|(_, gone)| !**gone)
            .map(|(photo, _)| photo.clone())
            .collect();
        SeriesPhotos::new(&grouping, &left)
    }

    fn names(photos: &[&Photo]) -> Vec<String> {
        photos
            .iter()
            .map(|p| p.path.file_stem().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    fn nothing_measured(_: &Photo) -> bool {
        false
    }

    fn pending_names(series: &SeriesPhotos, measured: &HashSet<&str>) -> Vec<String> {
        let pending = series.pending(
            |p| measured.contains(p.path.file_stem().unwrap().to_str().unwrap()),
            None,
        );
        names(&pending)
    }

    #[test]
    fn only_photos_of_series_are_queued_newest_series_first() {
        let all = timeline();
        let series = series_photos(&all, &[false; 8], 10, &Pins::default());

        assert_eq!(series.len(), 5);
        assert_eq!(
            names(&series.pending(nothing_measured, None)),
            ["a1", "a2", "b1", "b2", "b3"]
        );
    }

    #[test]
    fn no_series_means_nothing_to_measure() {
        assert_eq!(
            SeriesPhotos::default().pending(nothing_measured, None),
            Vec::<&Photo>::new()
        );
        let one = vec![photo("x", 0)];
        let series = series_photos(&one, &[false], 10, &Pins::default());
        assert!(series.is_empty());
        assert_eq!(series.len(), 0);
    }

    #[test]
    fn measured_photos_are_left_out() {
        let all = timeline();
        let series = series_photos(&all, &[false; 8], 10, &Pins::default());

        let measured = HashSet::from(["a1", "b2"]);
        assert_eq!(pending_names(&series, &measured), ["a2", "b1", "b3"]);
        let all_measured = HashSet::from(["a1", "a2", "b1", "b2", "b3"]);
        assert_eq!(pending_names(&series, &all_measured), Vec::<String>::new());
    }

    #[test]
    fn a_larger_gap_queues_the_new_series_and_a_smaller_one_nothing_new() {
        let all = timeline();
        let measured = HashSet::from(["a1", "a2", "b1", "b2", "b3"]);

        let larger = series_photos(&all, &[false; 8], 30, &Pins::default());
        assert_eq!(pending_names(&larger, &measured), ["single", "c1", "c2"]);

        let smaller = series_photos(&all, &[false; 8], 1, &Pins::default());
        assert!(smaller.is_empty());
    }

    #[test]
    fn rejected_photos_are_dropped_and_a_series_left_with_one_photo_too() {
        let all = timeline();
        // a2 and b1 rejected: a1 stands alone, b2 and b3 stay a series.
        let removed = [false, true, false, true, false, false, false, false];
        let series = series_photos(&all, &removed, 10, &Pins::default());

        assert_eq!(names(&series.pending(nothing_measured, None)), ["b2", "b3"]);
    }

    #[test]
    fn undoing_a_rejection_queues_the_photo_again() {
        let all = timeline();
        let measured = HashSet::from(["a1", "b2", "b3"]);
        let rejected = series_photos(
            &all,
            &[false, true, false, true, false, false, false, false],
            10,
            &Pins::default(),
        );
        assert_eq!(pending_names(&rejected, &measured), Vec::<String>::new());

        let restored = series_photos(&all, &[false; 8], 10, &Pins::default());
        assert_eq!(pending_names(&restored, &measured), ["a2", "b1"]);
    }

    #[test]
    fn edits_queue_new_series_members_and_drop_photos_taken_out() {
        let all = timeline();
        let joined = Pin::Series(crate::series::ManualSeriesId(1));
        let pins: Pins = ["a1", "a2", "single"]
            .into_iter()
            .map(|name| (PathBuf::from(format!("/g/{name}.jpg")), joined))
            .chain([(PathBuf::from("/g/b3.jpg"), Pin::Single)])
            .collect();
        let measured = HashSet::from(["a1", "a2", "b1", "b2", "b3"]);

        let series = series_photos(&all, &[false; 8], 10, &pins);

        assert_eq!(series.len(), 5);
        assert_eq!(pending_names(&series, &measured), ["single"]);
        assert!(!series.photos().any(|p| p.path.ends_with("b3.jpg")));
    }

    #[test]
    fn a_refresh_adds_its_new_photos() {
        let mut all = timeline();
        all.insert(2, photo("a3", 4));
        let measured = HashSet::from(["a1", "a2", "b1", "b2", "b3"]);

        let series = series_photos(&all, &[false; 9], 10, &Pins::default());

        assert_eq!(pending_names(&series, &measured), ["a3"]);
    }

    #[test]
    fn the_priority_series_comes_first() {
        let all = timeline();
        let series = series_photos(&all, &[false; 8], 10, &Pins::default());
        let b2 = PathBuf::from("/g/b2.jpg");

        assert_eq!(
            names(&series.pending(nothing_measured, Some(&b2))),
            ["b1", "b2", "b3", "a1", "a2"]
        );
        let single = PathBuf::from("/g/single.jpg");
        assert_eq!(
            names(&series.pending(nothing_measured, Some(&single))),
            ["a1", "a2", "b1", "b2", "b3"]
        );
    }

    #[test]
    fn series_given_as_lists_keep_only_those_of_two_or_more() {
        let series = SeriesPhotos::from(vec![
            vec![photo("a1", 0), photo("a2", 1)],
            vec![photo("s", 10)],
            vec![],
        ]);
        assert_eq!(series.len(), 2);
    }
}
