//! How sharp a photo looks, as the width of its sharpest edges (edge width
//! as in Marziliano et al. 2002, faint edges weighted as in CPBD, Narvekar
//! & Karam 2011). The width depends on the scene as much as on focus, so it
//! compares photos of the same scene (a series), not photos of any scene.

use image::{GrayImage, imageops};

use super::edges::{Axis, Edge, find_edges};
use super::tiles::{TileGrid, lowest_share_mean};

/// How much wider an edge of at most [`LOW_CONTRAST`] may be to count the
/// same: blur is harder to see on faint edges (as in CPBD).
const LOW_CONTRAST_FACTOR: f32 = 1.4;

/// Blur (σ in pixels) applied before edges are searched: it takes away the
/// narrow edges of noise and hardly touches real ones.
const SMOOTHING: f32 = 0.7;

/// Share of the width and height along each side, in percent, whose edges do
/// not count: frames drawn around a photo are always perfectly sharp.
const MARGIN_PERCENT: u32 = 4;

/// Contrast, in 8-bit levels, up to which [`LOW_CONTRAST_FACTOR`] applies.
const LOW_CONTRAST: f32 = 50.0;

/// Share of a tile's edges, in percent, taken as its narrowest.
const NARROWEST_PERCENT: usize = 5;

/// Fewest edge pixels a tile needs to be judged.
const MIN_TILE_EDGES: usize = 128;

/// Fewest edge pixels measured along one axis for that axis to count in its
/// tile (see [`TileEdges::width`]).
const MIN_AXIS_EDGES: usize = 16;

/// Share of the judged tiles, in percent, whose mean width is the photo's.
const NARROWEST_TILES_PERCENT: usize = 10;

/// Fewest judged tiles a photo needs to get a width.
const MIN_TILES: usize = 4;

/// The width of a photo's sharpest edges, in hundredths of a pixel of the
/// prepared image (see [`super::prepare`]), from 10 % to 90 % of their
/// rise: smaller is sharper. A Gaussian blur of σ is about 2.56 σ wide.
/// Meaningful only against photos of the same scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeWidth(u16);

impl EdgeWidth {
    /// The width in hundredths of a pixel.
    #[must_use]
    pub fn hundredths(self) -> u16 {
        self.0
    }

    /// The width in pixels.
    #[must_use]
    pub fn pixels(self) -> f32 {
        f32::from(self.0) / 100.0
    }

    /// The width of `pixels`, rounded to a hundredth and kept within
    /// 0–655.35 px.
    fn from_pixels(pixels: f64) -> Self {
        let hundredths = (pixels * 100.0).round().clamp(0.0, f64::from(u16::MAX));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to the range of u16 above"
        )]
        Self(hundredths as u16)
    }
}

impl From<u16> for EdgeWidth {
    fn from(hundredths: u16) -> Self {
        Self(hundredths)
    }
}

impl From<EdgeWidth> for u16 {
    fn from(width: EdgeWidth) -> Self {
        width.0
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

    /// The width of the tile's narrowest edges along its worse axis, if it
    /// has enough edges to judge. The narrowest edges count, because
    /// blurred background edges share tiles with a sharp subject. The worse
    /// axis counts, because motion blur widens the edges across one axis
    /// only.
    fn width(&self) -> Option<f64> {
        if self.horizontal.len() + self.vertical.len() < MIN_TILE_EDGES {
            return None;
        }
        [&self.horizontal, &self.vertical]
            .into_iter()
            .filter(|widths| widths.len() >= MIN_AXIS_EDGES)
            .map(|widths| f64::from(narrowest(widths)))
            .max_by(f64::total_cmp)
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

/// The edge width of the prepared image (see [`super::prepare`]): the mean
/// width of its [`NARROWEST_TILES_PERCENT`] % sharpest tiles, or `None` if
/// it has too few edges to judge (fog, a clear sky, a plain wall, a tiny
/// image).
#[must_use]
pub fn edge_width(image: &GrayImage) -> Option<EdgeWidth> {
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
    let widths = grid.tiles().iter().filter_map(TileEdges::width).collect();
    lowest_share_mean(widths, NARROWEST_TILES_PERCENT, MIN_TILES).map(EdgeWidth::from_pixels)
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

    /// The edge width of `image` in pixels.
    fn width(image: &GrayImage) -> f32 {
        edge_width(image).expect("judged").pixels()
    }

    /// The relative value of `image` against `sharpest`, as the marks use it.
    fn relative(image: &GrayImage, sharpest: &GrayImage) -> f32 {
        width(image) / width(sharpest)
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
    fn the_width_grows_strictly_with_gaussian_blur() {
        let sharp = photo();
        let widths: Vec<f32> = [0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0]
            .iter()
            .map(|&sigma| {
                if sigma == 0.0 {
                    width(&sharp)
                } else {
                    width(&imageops::blur(&sharp, sigma))
                }
            })
            .collect();
        assert!(widths.windows(2).all(|w| w[0] < w[1]), "{widths:?}");
    }

    #[test]
    fn the_width_grows_strictly_with_motion_blur() {
        let sharp = photo();
        let mut widths = vec![width(&sharp)];
        widths.extend([3, 6, 9, 15].map(|length| width(&motion_blur(&sharp, length))));
        assert!(widths.windows(2).all(|w| w[0] < w[1]), "{widths:?}");
    }

    #[test]
    fn clear_blur_is_well_above_a_drop_threshold() {
        let sharp = photo();
        assert!(relative(&imageops::blur(&sharp, 2.0), &sharp) >= 1.5);
        assert!(relative(&motion_blur(&sharp, 9), &sharp) >= 1.5);
        assert!(relative(&imageops::blur(&sharp, 0.3), &sharp) < 1.15);
    }

    #[test]
    fn contrast_hardly_changes_the_width() {
        let strong = scene(1200, 900, 30, 220, 17);
        let faint = scene(1200, 900, 90, 160, 17);
        let ratio = width(&faint) / width(&strong);
        assert!((0.85..1.15).contains(&ratio), "{ratio}");
    }

    #[test]
    fn a_sharp_subject_on_a_blurred_background_has_the_subjects_width() {
        let sharp = photo();
        let mut image = imageops::blur(&sharp, 4.0);
        let subject = imageops::crop_imm(&sharp, 300, 200, 512, 512).to_image();
        imageops::replace(&mut image, &subject, 300, 200);
        assert!(
            relative(&image, &sharp) < 1.1,
            "{}",
            relative(&image, &sharp)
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
        assert!(relative(&image, &sharp) < 1.1);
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
        assert!(
            relative(&mixed, &sharp) < 1.1,
            "{}",
            relative(&mixed, &sharp)
        );
    }

    #[test]
    fn noise_does_not_make_a_blurred_photo_narrow() {
        let sharp = photo();
        let blurred = imageops::blur(&sharp, 4.0);
        let noisy_blurred = noisy(&blurred, 6, 5);
        assert!(
            relative(&noisy_blurred, &sharp) >= 1.5,
            "{}",
            relative(&noisy_blurred, &sharp)
        );
    }

    #[test]
    fn a_drawn_frame_does_not_make_a_blurred_photo_narrow() {
        let blurred = imageops::blur(&photo(), 3.0);
        let framed = GrayImage::from_fn(1200, 900, |x, y| {
            let inside = (20..1180).contains(&x) && (20..880).contains(&y);
            if inside {
                *blurred.get_pixel(x, y)
            } else {
                Luma([255])
            }
        });
        let ratio = width(&framed) / width(&blurred);
        assert!((0.95..1.05).contains(&ratio), "{ratio}");
    }

    #[test]
    fn rotation_does_not_change_the_width() {
        // A square of whole tiles, so the rotated tiles cover the same pixels.
        let square = scene(1024, 1024, 30, 220, 13);
        for image in [
            square.clone(),
            imageops::blur(&square, 1.5),
            imageops::blur(&square, 2.0),
        ] {
            let rotated = imageops::rotate90(&image);
            let ratio = width(&rotated) / width(&image);
            assert!((0.97..1.03).contains(&ratio), "{ratio}");
        }
    }

    #[test]
    fn scaling_down_a_large_sharp_photo_keeps_it_narrow() {
        let sharp = photo();
        let large = imageops::resize(
            &scene(2400, 1800, 30, 220, 9),
            2000,
            1500,
            FilterType::Triangle,
        );
        let ratio = width(&large) / width(&sharp);
        assert!(ratio < 1.15, "{ratio}");
    }

    #[test]
    fn plain_images_have_no_width() {
        assert_eq!(
            edge_width(&GrayImage::from_pixel(1200, 900, Luma([128]))),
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
            edge_width(&small_square),
            None,
            "its edges fill too few tiles"
        );
        assert_eq!(
            edge_width(&noisy(&GrayImage::from_pixel(1200, 900, Luma([128])), 3, 1)),
            None
        );
    }

    #[test]
    fn tiny_and_odd_images_never_fail() {
        for (w, h) in [(0, 0), (1, 1), (100, 100), (2000, 3), (3, 2000)] {
            assert_eq!(edge_width(&GrayImage::new(w, h)), None, "{w}×{h}");
        }
        let panorama = scene(2000, 200, 30, 220, 4);
        let ratio = width(&panorama) / width(&photo());
        assert!(ratio < 1.15, "{ratio}");
    }

    #[test]
    fn widths_convert_between_pixels_and_hundredths() {
        assert_eq!(EdgeWidth::from_pixels(1.234).hundredths(), 123);
        assert_eq!(EdgeWidth::from_pixels(1.235_1).hundredths(), 124);
        assert_eq!(EdgeWidth::from_pixels(-1.0).hundredths(), 0);
        assert_eq!(EdgeWidth::from_pixels(1e9).hundredths(), u16::MAX);
        assert!((EdgeWidth::from(250).pixels() - 2.5).abs() < f32::EPSILON);
        assert_eq!(u16::from(EdgeWidth::from(321)), 321);
        assert!(EdgeWidth::from(120) < EdgeWidth::from(121));
    }
}
