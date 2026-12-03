//! How sharp a photo looks, as an absolute score: how many of its edges are
//! about as narrow as a sharp edge can be, in the photo's best tiles
//! (edge width as in Marziliano et al. 2002, the just-noticeable blur width
//! as in CPBD, Narvekar & Karam 2011).

use image::{GrayImage, imageops};

use super::edges::{Axis, Edge, find_edges};
use super::tiles::{TileGrid, best_share_mean};

/// Widest edge (10–90 % of its rise), in pixels, that still counts fully
/// as sharp above [`LOW_CONTRAST`]. A Gaussian blur of σ is about 2.56 σ
/// wide.
const SHARP_WIDTH: f32 = 1.5;

/// Narrowest edge, in pixels, that counts as fully blurred above
/// [`LOW_CONTRAST`]; edges between [`SHARP_WIDTH`] and this count in part.
const BLURRED_WIDTH: f32 = 4.0;

/// How much wider an edge of at most [`LOW_CONTRAST`] may be for the same
/// credit: blur is harder to see on faint edges (as in CPBD).
const LOW_CONTRAST_FACTOR: f32 = 1.4;

/// Blur (σ in pixels) applied before edges are searched: it takes away the
/// narrow edges of noise and hardly touches real ones.
const SMOOTHING: f32 = 0.7;

/// Share of the width and height along each side, in percent, whose edges do
/// not count: frames drawn around a photo are always perfectly sharp.
const MARGIN_PERCENT: u32 = 4;

/// Contrast, in 8-bit levels, up to which [`LOW_CONTRAST_WIDTH`] applies.
const LOW_CONTRAST: f32 = 50.0;

/// Share of a tile's edges, in percent, taken as its narrowest.
const NARROWEST_PERCENT: usize = 5;

/// Fewest edge pixels a tile needs to be judged.
const MIN_TILE_EDGES: usize = 128;

/// Fewest edge pixels measured along one axis for that axis to count in its
/// tile (see [`TileEdges::credit`]).
const MIN_AXIS_EDGES: usize = 16;

/// Share of the judged tiles, in percent, whose mean is the photo's score.
const BEST_TILES_PERCENT: usize = 10;

/// Fewest judged tiles a photo needs to get a score.
const MIN_TILES: usize = 4;

/// How sharp a photo looks, from 0 (no sharp edges) to 100 (every edge of
/// its best tiles sharp). Comparable between photos of any scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sharpness(u8);

impl Sharpness {
    /// The score, 0–100.
    #[must_use]
    pub fn value(self) -> u8 {
        self.0
    }

    /// The score for a share of sharp edges from 0.0 to 1.0 (clamped).
    fn from_share(share: f64) -> Self {
        let percent = (share.clamp(0.0, 1.0) * 100.0).round();
        // In 0..=100 after the clamp, so the cast is exact.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=100 above"
        )]
        Self(percent as u8)
    }
}

/// A sharpness score above 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("sharpness {0} is above 100")]
pub struct SharpnessOutOfRange(pub u8);

impl TryFrom<u8> for Sharpness {
    type Error = SharpnessOutOfRange;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if value <= 100 {
            Ok(Self(value))
        } else {
            Err(SharpnessOutOfRange(value))
        }
    }
}

impl From<Sharpness> for u8 {
    fn from(sharpness: Sharpness) -> Self {
        sharpness.0
    }
}

/// The widths of the edges of one tile, per axis, scaled so that faint edges
/// compare with strong ones (see [`LOW_CONTRAST_FACTOR`]).
#[derive(Debug, Clone, Default)]
struct TileEdges {
    horizontal: Vec<f32>,
    vertical: Vec<f32>,
}

impl TileEdges {
    fn add(&mut self, edge: &Edge) {
        let widths = match edge.axis {
            Axis::Horizontal => &mut self.horizontal,
            Axis::Vertical => &mut self.vertical,
        };
        widths.push(comparable_width(edge));
    }

    /// How sharp the tile's narrowest edges are along its weaker axis, from
    /// 0.0 to 1.0, if it has enough edges to judge. The narrowest edges
    /// count, because blurred background edges share tiles with a sharp
    /// subject. The weaker axis counts, because motion blur widens the edges
    /// across one axis only.
    fn credit(&self) -> Option<f64> {
        if self.horizontal.len() + self.vertical.len() < MIN_TILE_EDGES {
            return None;
        }
        [&self.horizontal, &self.vertical]
            .into_iter()
            .filter(|widths| widths.len() >= MIN_AXIS_EDGES)
            .map(|widths| f64::from(width_credit(narrowest(widths))))
            .min_by(f64::total_cmp)
    }
}

/// The width that [`NARROWEST_PERCENT`] of `widths` (not empty) stay below.
fn narrowest(widths: &[f32]) -> f32 {
    let mut sorted = widths.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted
        .get(sorted.len() * NARROWEST_PERCENT / 100)
        .copied()
        .unwrap_or(f32::INFINITY)
}

/// How sharp the prepared image (see [`super::prepare`]) looks, or `None`
/// if it has too few edges to judge (fog, a clear sky, a plain wall, a tiny
/// image).
#[must_use]
pub fn sharpness(image: &GrayImage) -> Option<Sharpness> {
    let mut grid: TileGrid<TileEdges> = TileGrid::new(image.width(), image.height());
    // The blur panics on an empty image.
    if image.is_empty() {
        return None;
    }
    let smoothed = imageops::blur(image, SMOOTHING);
    find_edges(&smoothed, |edge| {
        if !off_margin(&edge, image.dimensions()) {
            return;
        }
        if let Some(tile) = grid.tile_mut(edge.x, edge.y) {
            tile.add(&edge);
        }
    });
    let credits = grid.tiles().iter().filter_map(TileEdges::credit).collect();
    best_share_mean(credits, BEST_TILES_PERCENT, MIN_TILES).map(Sharpness::from_share)
}

/// Whether `edge` lies off the margin of an image of the given size.
fn off_margin(edge: &Edge, (width, height): (u32, u32)) -> bool {
    let inside = |at: u32, size: u32| {
        let margin = size * MARGIN_PERCENT / 100;
        (margin..size - margin).contains(&at)
    };
    inside(edge.x, width) && inside(edge.y, height)
}

/// The width of `edge`, made smaller for faint edges.
fn comparable_width(edge: &Edge) -> f32 {
    if edge.contrast <= LOW_CONTRAST {
        edge.width / LOW_CONTRAST_FACTOR
    } else {
        edge.width
    }
}

/// How sharp an edge of `width` counts, from 1.0 (at most [`SHARP_WIDTH`])
/// to 0.0 (at least [`BLURRED_WIDTH`]), linear in between.
fn width_credit(width: f32) -> f32 {
    ((BLURRED_WIDTH - width) / (BLURRED_WIDTH - SHARP_WIDTH)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use image::imageops::FilterType;
    use image::{GrayImage, Luma};

    use super::*;

    /// A deterministic pseudo-random sequence (an LCG), so tests never
    /// depend on real randomness.
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self, below: u32) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            u32::try_from((self.0 >> 33) % u64::from(below)).unwrap()
        }
    }

    /// Overlapping rectangles of random levels between `low` and `high`, as
    /// sharp as a good lens renders them (a slight blur of σ 0.6).
    fn scene(width: u32, height: u32, low: u8, high: u8, seed: u64) -> GrayImage {
        let mut rng = Lcg(seed);
        let mut image = GrayImage::from_pixel(width, height, Luma([low]));
        let span = u32::from(high - low) + 1;
        for _ in 0..(width * height / 4000) {
            let (x, y) = (rng.next(width), rng.next(height));
            let (w, h) = (8 + rng.next(80), 8 + rng.next(80));
            let level = Luma([low + u8::try_from(rng.next(span)).unwrap()]);
            for py in y..(y + h).min(height) {
                for px in x..(x + w).min(width) {
                    image.put_pixel(px, py, level);
                }
            }
        }
        imageops::blur(&image, 0.6)
    }

    fn photo() -> GrayImage {
        scene(1200, 900, 30, 220, 7)
    }

    fn score(image: &GrayImage) -> u8 {
        sharpness(image).expect("judged").value()
    }

    /// `image` with every row averaged over `length` pixels: horizontal
    /// motion blur.
    fn motion_blur(image: &GrayImage, length: u32) -> GrayImage {
        GrayImage::from_fn(image.width(), image.height(), |x, y| {
            let end = (x + length).min(image.width());
            let sum: u32 = (x..end)
                .map(|px| u32::from(image.get_pixel(px, y).0[0]))
                .sum();
            Luma([u8::try_from(sum / (end - x)).unwrap()])
        })
    }

    /// `image` with uniform noise of ±`amplitude` levels added.
    fn noisy(image: &GrayImage, amplitude: u8, seed: u64) -> GrayImage {
        let mut rng = Lcg(seed);
        let span = 2 * u32::from(amplitude) + 1;
        GrayImage::from_fn(image.width(), image.height(), |x, y| {
            let level = i32::from(image.get_pixel(x, y).0[0]);
            let noise = i32::try_from(rng.next(span)).unwrap() - i32::from(amplitude);
            Luma([u8::try_from((level + noise).clamp(0, 255)).unwrap()])
        })
    }

    #[test]
    fn scores_fall_strictly_as_blur_grows() {
        let sharp = photo();
        let scores: Vec<u8> = [0.0, 0.5, 1.0, 1.5, 2.0]
            .iter()
            .map(|&sigma| {
                if sigma == 0.0 {
                    score(&sharp)
                } else {
                    score(&imageops::blur(&sharp, sigma))
                }
            })
            .collect();
        assert!(scores.windows(2).all(|w| w[0] > w[1]), "{scores:?}");
    }

    #[test]
    fn a_sharp_photo_scores_high_and_a_blurred_one_low() {
        let sharp = photo();
        assert!(score(&sharp) >= 90, "{}", score(&sharp));
        assert!(score(&imageops::blur(&sharp, 2.0)) <= 50);
        assert!(score(&imageops::blur(&sharp, 4.0)) <= 20);
    }

    #[test]
    fn sharp_scenes_of_any_texture_and_contrast_stay_above_blurred_ones() {
        let checkerboard = imageops::blur(
            &GrayImage::from_fn(1200, 900, |x, y| {
                Luma([if (x / 16 + y / 16) % 2 == 0 { 40 } else { 210 }])
            }),
            0.6,
        );
        let sparse_lines = imageops::blur(
            &GrayImage::from_fn(1200, 900, |x, y| {
                Luma([if x % 90 < 3 || y % 70 < 3 { 30 } else { 200 }])
            }),
            0.6,
        );
        let low_contrast = scene(1200, 900, 100, 150, 11);
        let busy = scene(1200, 900, 0, 255, 3);
        for (name, image) in [
            ("checkerboard", checkerboard),
            ("sparse lines", sparse_lines),
            ("low contrast", low_contrast),
            ("busy", busy),
        ] {
            // 50 is about where a photo stops looking sharp.
            assert!(score(&image) > 50, "{name}: {}", score(&image));
            let blurred = score(&imageops::blur(&image, 2.0));
            assert!(blurred < 50, "{name} blurred: {blurred}");
        }
    }

    #[test]
    fn a_sharp_subject_on_a_blurred_background_scores_like_the_subject() {
        let sharp = photo();
        let mut image = imageops::blur(&sharp, 4.0);
        let subject = imageops::crop_imm(&sharp, 300, 200, 512, 512).to_image();
        imageops::replace(&mut image, &subject, 300, 200);
        assert!(
            score(&image) >= score(&sharp) - 5,
            "{} vs {}",
            score(&image),
            score(&sharp)
        );
    }

    #[test]
    fn a_blurred_subject_on_a_sharp_background_is_not_caught() {
        // Known limit (back-focus): the sharp background's tiles decide.
        let sharp = photo();
        let mut image = sharp.clone();
        let subject = imageops::blur(
            &imageops::crop_imm(&sharp, 300, 200, 512, 512).to_image(),
            4.0,
        );
        imageops::replace(&mut image, &subject, 300, 200);
        assert!(score(&image) >= 80);
    }

    #[test]
    fn motion_blur_lowers_the_score() {
        let sharp = photo();
        assert!(score(&motion_blur(&sharp, 9)) <= score(&sharp) / 2);
    }

    #[test]
    fn noise_does_not_make_a_blurred_photo_sharp() {
        let blurred = imageops::blur(&photo(), 4.0);
        let score = score(&noisy(&blurred, 6, 5));
        assert!(score <= 30, "{score}");
    }

    #[test]
    fn a_sharp_subject_sharing_its_tiles_with_a_blurred_background_is_sharp() {
        // Half of every tile is sharp and half strongly blurred.
        let sharp = photo();
        let blurred = imageops::blur(&sharp, 6.0);
        let mixed = GrayImage::from_fn(1200, 900, |x, y| {
            if y % 128 < 64 {
                *sharp.get_pixel(x, y)
            } else {
                *blurred.get_pixel(x, y)
            }
        });
        assert!(score(&mixed) >= 90, "{}", score(&mixed));
    }

    #[test]
    fn a_drawn_frame_does_not_make_a_blurred_photo_sharp() {
        let blurred = imageops::blur(&photo(), 3.0);
        let framed = GrayImage::from_fn(1200, 900, |x, y| {
            let inside = (20..1180).contains(&x) && (20..880).contains(&y);
            if inside {
                *blurred.get_pixel(x, y)
            } else {
                Luma([255])
            }
        });
        assert!(score(&framed).abs_diff(score(&blurred)) <= 5);
    }

    #[test]
    fn rotation_does_not_change_the_score() {
        // A square of whole tiles, so the rotated tiles cover the same pixels.
        let square = scene(1024, 1024, 30, 220, 13);
        for image in [
            square.clone(),
            imageops::blur(&square, 1.5),
            imageops::blur(&square, 2.0),
        ] {
            let rotated = imageops::rotate90(&image);
            assert!(
                score(&image).abs_diff(score(&rotated)) <= 3,
                "{} vs {}",
                score(&image),
                score(&rotated)
            );
        }
    }

    #[test]
    fn scaling_a_sharp_photo_keeps_it_sharp() {
        let large = imageops::resize(
            &scene(2400, 1800, 30, 220, 9),
            2000,
            1500,
            FilterType::Triangle,
        );
        assert!(score(&large) >= 90, "{}", score(&large));
    }

    #[test]
    fn plain_images_have_no_score() {
        assert_eq!(
            sharpness(&GrayImage::from_pixel(1200, 900, Luma([128]))),
            None
        );
        let small_square = GrayImage::from_fn(1200, 900, |x, y| {
            Luma([if (140..240).contains(&x) && (140..240).contains(&y) {
                50
            } else {
                200
            }])
        });
        assert_eq!(
            sharpness(&small_square),
            None,
            "its edges fill too few tiles"
        );
        assert_eq!(
            sharpness(&noisy(&GrayImage::from_pixel(1200, 900, Luma([128])), 3, 1)),
            None
        );
    }

    #[test]
    fn tiny_and_odd_images_never_fail() {
        for (w, h) in [(0, 0), (1, 1), (100, 100), (2000, 3), (3, 2000)] {
            assert_eq!(sharpness(&GrayImage::new(w, h)), None, "{w}×{h}");
        }
        let panorama = scene(2000, 200, 30, 220, 4);
        assert!(score(&panorama) >= 90);
    }

    #[test]
    fn scores_are_at_most_100() {
        assert_eq!(Sharpness::try_from(100).map(u8::from), Ok(100));
        assert_eq!(Sharpness::try_from(101), Err(SharpnessOutOfRange(101)));
        assert_eq!(Sharpness::from_share(1.7).value(), 100);
        assert_eq!(Sharpness::from_share(-0.2).value(), 0);
        assert_eq!(Sharpness::from_share(0.425).value(), 43);
    }
}
