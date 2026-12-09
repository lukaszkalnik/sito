//! Focus marks: within each series, which photos are the sharpest and which
//! are clearly less sharp than the sharpest one, from the photos' edge
//! widths (see [`crate::analysis::sharpness`]). Smaller widths are sharper;
//! the widths are compared within a series only, where the scene is the
//! same.

use std::collections::HashMap;

use crate::analysis::EdgeWidth;
use crate::series::Grouping;

/// The setting holding the drop threshold, in percent of extra edge width
/// (see [`FocusSettings::from_setting`]).
pub const DROP_SETTING: &str = "sharpness_drop";

/// The default drop threshold, in percent: a photo with edges at least 35 %
/// wider than the sharpest photo of its series is clearly less sharp.
pub const DEFAULT_DROP_PERCENT: u16 = 35;

/// Photos with edges at most this many percent wider than the sharpest
/// photo of their series count as equally sharp.
pub const TIE_PERCENT: u16 = 5;

/// The largest drop threshold the setting may hold, in percent.
const MAX_DROP_PERCENT: u16 = 1_000;

/// How the marks are given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusSettings {
    /// How many percent wider than the sharpest photo's edges a photo's
    /// edges must be for it to be marked [`FocusMark::LessSharp`].
    drop_percent: u16,
}

impl Default for FocusSettings {
    fn default() -> Self {
        Self {
            drop_percent: DEFAULT_DROP_PERCENT,
        }
    }
}

impl FocusSettings {
    /// The settings with the drop threshold stored in the setting
    /// [`DROP_SETTING`]: a whole number of percent from 1 to 1000; the
    /// default when the setting is missing or holds anything else.
    #[must_use]
    pub fn from_setting(value: Option<&str>) -> Self {
        value
            .and_then(|text| text.trim().parse::<u16>().ok())
            .filter(|percent| (1..=MAX_DROP_PERCENT).contains(percent))
            .map_or_else(Self::default, |drop_percent| Self { drop_percent })
    }

    /// The drop threshold in percent of extra edge width.
    #[must_use]
    pub fn drop_percent(self) -> u16 {
        self.drop_percent
    }
}

/// The edge widths of the photos left on the timeline that were judged, by
/// their position (as in the members of [`Grouping`]'s series). A photo not
/// measured yet or not judged has none.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Widths(HashMap<usize, EdgeWidth>);

impl Widths {
    /// The width of the photo at `position`, if it was judged.
    #[must_use]
    pub fn get(&self, position: usize) -> Option<EdgeWidth> {
        self.0.get(&position).copied()
    }
}

impl FromIterator<(usize, EdgeWidth)> for Widths {
    fn from_iter<I: IntoIterator<Item = (usize, EdgeWidth)>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

/// The mark of one photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FocusMark {
    /// The sharpest photo of its series (or within the tie tolerance of it),
    /// in a series with at least one [`FocusMark::LessSharp`] photo.
    Sharpest,
    /// Clearly less sharp than the sharpest photo of its series.
    LessSharp,
}

/// The marks of the photos left on the timeline, by position; photos
/// without a mark are not in it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FocusMarks(HashMap<usize, FocusMark>);

impl FocusMarks {
    /// The mark of the photo at `position`.
    #[must_use]
    pub fn get(&self, position: usize) -> Option<FocusMark> {
        self.0.get(&position).copied()
    }

    /// The positions marked `mark`, ascending.
    #[must_use]
    pub fn positions(&self, mark: FocusMark) -> Vec<usize> {
        let mut positions: Vec<usize> = self
            .0
            .iter()
            .filter(|&(_, &m)| m == mark)
            .map(|(&position, _)| position)
            .collect();
        positions.sort_unstable();
        positions
    }

    /// Whether no photo is marked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The marks of the series of `grouping`, from the photos' `widths`.
///
/// Only series with at least two judged photos are marked. In such a series
/// a photo whose width is at least the drop threshold of `settings` above
/// the narrowest width is [`FocusMark::LessSharp`]; when there is one, the
/// photos within [`TIE_PERCENT`] of the narrowest are
/// [`FocusMark::Sharpest`]. Photos in between, unjudged photos and single
/// photos get no mark.
#[must_use]
pub fn focus_marks(grouping: &Grouping, widths: &Widths, settings: FocusSettings) -> FocusMarks {
    FocusMarks(
        grouping
            .series
            .iter()
            .flat_map(|series| series_marks(&series.members, widths, settings))
            .collect(),
    )
}

/// The marks of one series' `members`.
fn series_marks(
    members: &[usize],
    widths: &Widths,
    settings: FocusSettings,
) -> Vec<(usize, FocusMark)> {
    let judged: Vec<(usize, u32)> = members
        .iter()
        .filter_map(|&position| Some((position, widths.get(position)?.hundredths().into())))
        .collect();
    let Some(narrowest) = judged.iter().map(|&(_, width)| width).min() else {
        return Vec::new();
    };
    if judged.len() < 2 {
        return Vec::new();
    }
    let marks: Vec<(usize, Option<FocusMark>)> = judged
        .iter()
        .map(|&(position, width)| (position, mark_of(width, narrowest, settings)))
        .collect();
    if !marks
        .iter()
        .any(|(_, mark)| *mark == Some(FocusMark::LessSharp))
    {
        return Vec::new();
    }
    marks
        .into_iter()
        .filter_map(|(position, mark)| Some((position, mark?)))
        .collect()
}

/// The mark of a photo of `width` in a series whose narrowest width is
/// `narrowest` (both in hundredths of a pixel), compared in whole numbers
/// so a value right at a threshold is never off by rounding.
fn mark_of(width: u32, narrowest: u32, settings: FocusSettings) -> Option<FocusMark> {
    let scaled = width * 100;
    if scaled <= narrowest * (100 + u32::from(TIE_PERCENT)) {
        Some(FocusMark::Sharpest)
    } else if scaled >= narrowest * (100 + u32::from(settings.drop_percent)) {
        Some(FocusMark::LessSharp)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use chrono::{NaiveDate, NaiveDateTime};

    use super::*;
    use crate::metadata::Orientation;
    use crate::series::{Arrangement, ManualSeriesId, Pin, Pins, Series, SeriesKind, SeriesLabel};
    use crate::timeline::{ExifInfo, Photo, TimeSource};

    /// A grouping of `count` photos with the series `series` (positions).
    fn grouping(count: usize, series: &[&[usize]]) -> Grouping {
        let series: Vec<Series> = series
            .iter()
            .map(|members| Series {
                members: members.to_vec(),
                label: SeriesLabel::Plain,
                kind: SeriesKind::Automatic,
            })
            .collect();
        Grouping {
            arrangement: Arrangement::new(count, &series),
            series,
            pinned_singles: Vec::new(),
        }
    }

    /// Widths in hundredths of a pixel by position; `None` for unjudged.
    fn widths(values: &[Option<u16>]) -> Widths {
        values
            .iter()
            .enumerate()
            .filter_map(|(position, width)| Some((position, EdgeWidth::from((*width)?))))
            .collect()
    }

    fn marks(grouping: &Grouping, values: &[Option<u16>]) -> (Vec<usize>, Vec<usize>) {
        let marks = focus_marks(grouping, &widths(values), FocusSettings::default());
        (
            marks.positions(FocusMark::Sharpest),
            marks.positions(FocusMark::LessSharp),
        )
    }

    fn none() -> (Vec<usize>, Vec<usize>) {
        (Vec::new(), Vec::new())
    }

    #[test]
    fn no_series_gives_no_marks() {
        assert!(
            focus_marks(
                &Grouping::default(),
                &Widths::default(),
                FocusSettings::default()
            )
            .is_empty()
        );
        assert_eq!(marks(&grouping(1, &[]), &[Some(100)]), none());
    }

    #[test]
    fn a_series_of_two_marks_both() {
        let two = grouping(2, &[&[0, 1]]);
        assert_eq!(marks(&two, &[Some(100), Some(200)]), (vec![0], vec![1]));
        assert_eq!(marks(&two, &[Some(200), Some(100)]), (vec![1], vec![0]));
    }

    #[test]
    fn the_sharpest_is_found_first_in_the_middle_and_last() {
        let many = grouping(4, &[&[0, 1, 2, 3]]);
        let cases: [([Option<u16>; 4], usize); 3] = [
            ([Some(100), Some(200), Some(120), Some(300)], 0),
            ([Some(200), Some(120), Some(100), Some(300)], 2),
            ([Some(200), Some(120), Some(300), Some(100)], 3),
        ];
        for (values, sharpest) in cases {
            let (best, less) = marks(&many, &values);
            assert_eq!(best, [sharpest], "{values:?}");
            // 120 is within neither the tie nor the drop.
            assert!(!less.contains(&sharpest));
            assert_eq!(less.len(), 2, "{values:?}");
        }
    }

    #[test]
    fn the_drop_threshold_is_inclusive() {
        let two = grouping(2, &[&[0, 1]]);
        assert_eq!(marks(&two, &[Some(200), Some(270)]), (vec![0], vec![1]));
        assert_eq!(marks(&two, &[Some(200), Some(269)]), none());
    }

    #[test]
    fn photos_within_the_tie_tolerance_are_all_sharpest() {
        let three = grouping(3, &[&[0, 1, 2]]);
        assert_eq!(
            marks(&three, &[Some(200), Some(210), Some(300)]),
            (vec![0, 1], vec![2])
        );
        assert_eq!(
            marks(&three, &[Some(200), Some(211), Some(300)]),
            (vec![0], vec![2])
        );
    }

    #[test]
    fn a_series_of_equally_sharp_photos_gets_no_marks() {
        let three = grouping(3, &[&[0, 1, 2]]);
        assert_eq!(marks(&three, &[Some(200), Some(220), Some(260)]), none());
        assert_eq!(marks(&three, &[Some(200), Some(200), Some(200)]), none());
    }

    #[test]
    fn unjudged_photos_get_no_mark_and_do_not_count() {
        let three = grouping(3, &[&[0, 1, 2]]);
        assert_eq!(
            marks(&three, &[Some(100), None, Some(200)]),
            (vec![0], vec![2])
        );
        assert_eq!(marks(&three, &[Some(100), None, None]), none());
        assert_eq!(marks(&three, &[None, None, None]), none());
    }

    #[test]
    fn single_photos_are_never_marked() {
        let mixed = grouping(4, &[&[0, 1], &[3]]);
        assert_eq!(
            marks(&mixed, &[Some(100), Some(200), Some(10), Some(1_000)]),
            (vec![0], vec![1])
        );
    }

    #[test]
    fn each_series_is_compared_on_its_own() {
        let two_series = grouping(4, &[&[0, 1], &[2, 3]]);
        assert_eq!(
            marks(&two_series, &[Some(400), Some(600), Some(100), Some(105)]),
            (vec![0], vec![1])
        );
    }

    #[test]
    fn the_drop_comes_from_the_setting() {
        let two = grouping(2, &[&[0, 1]]);
        let values = widths(&[Some(100), Some(130)]);
        let strict = FocusSettings::from_setting(Some("30"));
        let marks = focus_marks(&two, &values, strict);
        assert_eq!(marks.get(0), Some(FocusMark::Sharpest));
        assert_eq!(marks.get(1), Some(FocusMark::LessSharp));
        assert!(focus_marks(&two, &values, FocusSettings::default()).is_empty());
    }

    #[test]
    fn an_invalid_setting_gives_the_default() {
        for value in [
            None,
            Some(""),
            Some("abc"),
            Some("0"),
            Some("-5"),
            Some("1001"),
            Some("1.35"),
        ] {
            assert_eq!(
                FocusSettings::from_setting(value),
                FocusSettings::default(),
                "{value:?}"
            );
        }
        assert_eq!(FocusSettings::from_setting(Some(" 50 ")).drop_percent(), 50);
        assert_eq!(FocusSettings::default().drop_percent(), 35);
    }

    #[test]
    fn a_zero_width_is_the_sharpest() {
        let two = grouping(2, &[&[0, 1]]);
        assert_eq!(marks(&two, &[Some(0), Some(100)]), (vec![0], vec![1]));
    }

    fn noon() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2024, 6, 1)
            .and_then(|d| d.and_hms_opt(12, 0, 0))
            .unwrap()
    }

    /// A photo named `name`, taken `seconds` before noon.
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

    /// Photos a–c within seconds, d 30 s before c (a series with them only
    /// at a larger gap); widths by name.
    fn timeline() -> (Vec<Photo>, HashMap<&'static str, u16>) {
        let photos = vec![photo("a", 0), photo("b", 2), photo("c", 4), photo("d", 34)];
        let widths = HashMap::from([("a", 100), ("b", 120), ("c", 210), ("d", 300)]);
        (photos, widths)
    }

    /// The marks of the photos of `all` not `removed`, by name, as the
    /// windows would see them: grouped at `gap` with `pins`.
    fn marks_by_name(
        all: &[Photo],
        removed: &[bool],
        gap: u64,
        pins: &Pins,
        widths: &HashMap<&str, u16>,
    ) -> Vec<(String, FocusMark)> {
        let grouping = Grouping::new(all, removed, Duration::from_secs(gap), pins);
        let left: Vec<&Photo> = all
            .iter()
            .zip(removed)
            .filter(|(_, gone)| !**gone)
            .map(|(photo, _)| photo)
            .collect();
        let name = |position: usize| {
            left[position]
                .path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        };
        let by_position: Widths = (0..left.len())
            .map(|position| (position, EdgeWidth::from(widths[name(position).as_str()])))
            .collect();
        let marks = focus_marks(&grouping, &by_position, FocusSettings::default());
        let mut named: Vec<(String, FocusMark)> = (0..left.len())
            .filter_map(|position| Some((name(position), marks.get(position)?)))
            .collect();
        named.sort_by(|a, b| a.0.cmp(&b.0));
        named
    }

    fn named(marks: &[(&str, FocusMark)]) -> Vec<(String, FocusMark)> {
        marks.iter().map(|(n, m)| ((*n).to_owned(), *m)).collect()
    }

    use FocusMark::{LessSharp, Sharpest};

    #[test]
    fn rejecting_the_sharpest_makes_the_next_one_sharpest_and_undo_brings_it_back() {
        let (all, widths) = timeline();
        let pins = Pins::default();

        let before = marks_by_name(&all, &[false; 4], 10, &pins, &widths);
        assert_eq!(before, named(&[("a", Sharpest), ("c", LessSharp)]));

        let rejected = marks_by_name(&all, &[true, false, false, false], 10, &pins, &widths);
        // c is 1.75 times as wide as b.
        assert_eq!(rejected, named(&[("b", Sharpest), ("c", LessSharp)]));

        let undone = marks_by_name(&all, &[false; 4], 10, &pins, &widths);
        assert_eq!(undone, before);
    }

    #[test]
    fn a_series_left_with_one_photo_has_no_marks() {
        let (all, widths) = timeline();
        let marks = marks_by_name(
            &all,
            &[true, true, false, false],
            10,
            &Pins::default(),
            &widths,
        );
        assert_eq!(marks, Vec::new());
    }

    #[test]
    fn a_photo_is_marked_only_at_a_gap_that_puts_it_in_a_series() {
        let (all, widths) = timeline();
        let pins = Pins::default();

        let small = marks_by_name(&all, &[false; 4], 10, &pins, &widths);
        assert!(!small.iter().any(|(name, _)| name == "d"));

        let large = marks_by_name(&all, &[false; 4], 30, &pins, &widths);
        assert_eq!(
            large,
            named(&[("a", Sharpest), ("c", LessSharp), ("d", LessSharp)])
        );

        let tiny = marks_by_name(&all, &[false; 4], 1, &pins, &widths);
        assert_eq!(tiny, Vec::new());
    }

    #[test]
    fn a_photo_taken_out_of_its_series_loses_its_mark_and_the_rest_are_marked_again() {
        let (all, widths) = timeline();
        let pins: Pins = [(PathBuf::from("/g/a.jpg"), Pin::Single)]
            .into_iter()
            .collect();

        let marks = marks_by_name(&all, &[false; 4], 10, &pins, &widths);

        assert_eq!(marks, named(&[("b", Sharpest), ("c", LessSharp)]));
    }

    #[test]
    fn a_manual_series_is_marked_like_any_other() {
        let (all, widths) = timeline();
        let joined = Pin::Series(ManualSeriesId(1));
        let pins: Pins = ["b", "d"]
            .into_iter()
            .map(|name| (PathBuf::from(format!("/g/{name}.jpg")), joined))
            .collect();

        let marks = marks_by_name(&all, &[false; 4], 10, &pins, &widths);

        // a and c stand around b: no automatic series across a pinned photo.
        assert_eq!(marks, named(&[("b", Sharpest), ("d", LessSharp)]));
    }
}
