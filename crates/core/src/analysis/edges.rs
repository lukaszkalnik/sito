//! Edge pixels of a grayscale image and how wide each edge is. As in
//! Marziliano et al. (2002), the edge runs from the local intensity minimum
//! to the local maximum across it; its width is measured between 10 % and
//! 90 % of that rise, so the long faint tails of a slightly soft edge do not
//! count.

use image::GrayImage;

/// Smallest Sobel gradient magnitude of an edge pixel. Kept low so that the
/// shallow slopes of blurred edges are still found; [`MIN_CONTRAST`] then
/// drops the noise.
const MIN_GRADIENT: f32 = 16.0;

/// Smallest difference, in 8-bit levels, between the two sides of an edge.
const MIN_CONTRAST: f32 = 35.0;

/// Farthest a walk goes from the edge pixel to either side, in pixels.
const MAX_WALK: usize = 16;

/// Smallest rise, in levels, that moves a walk's extreme one pixel on.
const MIN_STEP: f32 = 1.0;

/// Steps a walk goes on without a new extreme before it stops (a plateau).
const PATIENCE: usize = 1;

/// How far, in levels, the intensity may fall back during a walk before it
/// stops: noise on a slope does not end the edge.
const NOISE_TOLERANCE: f32 = 4.0;

/// One edge pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Edge {
    /// Column of the pixel.
    pub x: u32,
    /// Row of the pixel.
    pub y: u32,
    /// The axis the edge was measured along.
    pub axis: Axis,
    /// Width of the edge across it (10 % to 90 % of its rise), in pixels,
    /// corrected for the edge's angle to [`Edge::axis`].
    pub width: f32,
    /// Difference in levels between the edge's bright and dark side.
    pub contrast: f32,
}

/// The axis an edge is measured along: across a vertical edge
/// horizontally, across a horizontal edge vertically.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    Horizontal,
    Vertical,
}

/// Calls `visit` for every edge pixel of `image`: a local maximum of the
/// Sobel gradient magnitude along the gradient's direction (rounded to
/// horizontal or vertical), with enough gradient and contrast. Pixels on the
/// image's border are never edge pixels.
pub(crate) fn find_edges(image: &GrayImage, mut visit: impl FnMut(Edge)) {
    let plane = Plane::new(image);
    let gradients = Gradients::of(&plane);
    for y in 1..plane.height.saturating_sub(1) {
        for x in 1..plane.width.saturating_sub(1) {
            if let Some(edge) = edge_at(&plane, &gradients, x, y) {
                visit(edge);
            }
        }
    }
}

/// The edge at (`x`, `y`), if that pixel is one.
fn edge_at(plane: &Plane, gradients: &Gradients, x: usize, y: usize) -> Option<Edge> {
    let (gx, gy) = gradients.at(x, y);
    let magnitude = gx.hypot(gy);
    if magnitude < MIN_GRADIENT {
        return None;
    }
    let horizontal = gx.abs() >= gy.abs();
    let (dx, dy) = if horizontal { (1, 0) } else { (0, 1) };
    let before = gradients.magnitude(x - dx, y - dy);
    let after = gradients.magnitude(x + dx, y + dy);
    if magnitude <= before || magnitude < after {
        return None;
    }
    let along = if horizontal { gx } else { gy };
    let rising = Direction::of(along);
    let up = walk(plane, (x, y), (dx, dy), rising, Slope::Up);
    let down = walk(plane, (x, y), (dx, dy), rising.reversed(), Slope::Down);
    let contrast = up.level - down.level;
    if contrast < MIN_CONTRAST {
        return None;
    }
    let profile = Profile::across(plane, (x, y), (dx, dy), rising, (down.steps, up.steps));
    Some(Edge {
        x: u32::try_from(x).ok()?,
        y: u32::try_from(y).ok()?,
        axis: if horizontal {
            Axis::Horizontal
        } else {
            Axis::Vertical
        },
        width: profile.rise_width() * along.abs() / magnitude,
        contrast,
    })
}

/// The levels across an edge from its darkest to its brightest pixel.
struct Profile {
    levels: [f32; 2 * MAX_WALK + 1],
    len: usize,
}

impl Profile {
    /// The levels from `below` pixels before `centre` (against `rising`) to
    /// `above` pixels after it, along the axis `(dx, dy)`. The span must lie
    /// inside the plane (it was walked).
    fn across(
        plane: &Plane,
        centre: (usize, usize),
        axis: (usize, usize),
        rising: Direction,
        (below, above): (usize, usize),
    ) -> Self {
        let mut levels = [0.0; 2 * MAX_WALK + 1];
        let mut len = 0;
        let falling = rising.reversed();
        let points = (1..=below)
            .rev()
            .map(|step| (step, falling))
            .chain(std::iter::once((0, rising)))
            .chain((1..=above).map(|step| (step, rising)));
        for (step, direction) in points {
            if let (Some((x, y)), Some(slot)) = (
                offset(plane, centre, (axis.0 * step, axis.1 * step), direction),
                levels.get_mut(len),
            ) {
                *slot = plane.level(x, y);
                len += 1;
            }
        }
        Self { levels, len }
    }

    /// Distance in pixels between where the profile first reaches 10 % and
    /// 90 % of its rise, interpolated between pixels.
    fn rise_width(&self) -> f32 {
        let levels = self.levels.get(..self.len).unwrap_or_default();
        let (Some(&low), Some(&high)) = (levels.first(), levels.last()) else {
            return 0.0;
        };
        let rise = high - low;
        let crossing = |share: f32| first_crossing(levels, low + share * rise);
        match (crossing(0.1), crossing(0.9)) {
            (Some(start), Some(end)) => (end - start).max(0.0),
            _ => 0.0,
        }
    }
}

/// Where `levels` first reach `target`, interpolated between pixels.
fn first_crossing(levels: &[f32], target: f32) -> Option<f32> {
    levels
        .windows(2)
        .zip(0_u16..)
        .find_map(|(pair, index)| match pair {
            &[a, b] if a < target && b >= target => Some(f32::from(index) + (target - a) / (b - a)),
            _ => None,
        })
}

/// Which way along an axis a walk goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Forward,
    Backward,
}

impl Direction {
    /// The direction in which the intensity rises, for a gradient component.
    fn of(component: f32) -> Self {
        if component >= 0.0 {
            Self::Forward
        } else {
            Self::Backward
        }
    }

    fn reversed(self) -> Self {
        match self {
            Self::Forward => Self::Backward,
            Self::Backward => Self::Forward,
        }
    }
}

/// Whether a walk climbs to the edge's maximum or descends to its minimum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slope {
    Up,
    Down,
}

/// Where a walk ended: how many pixels from its start, at which level.
#[derive(Debug, Clone, Copy)]
struct WalkEnd {
    steps: usize,
    level: f32,
}

/// Walks from `start` along the axis `(dx, dy)` in `direction` while the
/// intensity keeps moving as `slope` says, and returns where its extreme
/// lies.
fn walk(
    plane: &Plane,
    start: (usize, usize),
    (dx, dy): (usize, usize),
    direction: Direction,
    slope: Slope,
) -> WalkEnd {
    let sign = match slope {
        Slope::Up => 1.0,
        Slope::Down => -1.0,
    };
    let mut best = sign * plane.level(start.0, start.1);
    let mut best_steps = 0;
    let mut stale = 0;
    for step in 1..=MAX_WALK {
        let Some((x, y)) = offset(plane, start, (dx * step, dy * step), direction) else {
            break;
        };
        let value = sign * plane.level(x, y);
        if value >= best + MIN_STEP {
            best = value;
            best_steps = step;
            stale = 0;
        } else if value < best - NOISE_TOLERANCE || stale >= PATIENCE {
            break;
        } else {
            stale += 1;
        }
    }
    WalkEnd {
        steps: best_steps,
        level: sign * best,
    }
}

/// `start` moved by `delta` in `direction`, if still inside the plane.
fn offset(
    plane: &Plane,
    start: (usize, usize),
    delta: (usize, usize),
    direction: Direction,
) -> Option<(usize, usize)> {
    let (x, y) = match direction {
        Direction::Forward => (start.0.checked_add(delta.0)?, start.1.checked_add(delta.1)?),
        Direction::Backward => (start.0.checked_sub(delta.0)?, start.1.checked_sub(delta.1)?),
    };
    (x < plane.width && y < plane.height).then_some((x, y))
}

/// The pixels of a grayscale image, addressed by column and row.
struct Plane<'a> {
    pixels: &'a [u8],
    width: usize,
    height: usize,
}

impl<'a> Plane<'a> {
    fn new(image: &'a GrayImage) -> Self {
        let (width, height) = image.dimensions();
        Self {
            pixels: image.as_raw(),
            width: usize::try_from(width).unwrap_or(0),
            height: usize::try_from(height).unwrap_or(0),
        }
    }

    /// The level at (`x`, `y`), which must lie inside the plane.
    fn level(&self, x: usize, y: usize) -> f32 {
        f32::from(self.pixels[y * self.width + x])
    }
}

/// Sobel gradients of every pixel off the border.
struct Gradients {
    /// Horizontal and vertical components, row by row; zero on the border.
    components: Vec<(f32, f32)>,
    width: usize,
}

impl Gradients {
    fn of(plane: &Plane) -> Self {
        let mut components = vec![(0.0, 0.0); plane.width * plane.height];
        for y in 1..plane.height.saturating_sub(1) {
            for x in 1..plane.width.saturating_sub(1) {
                components[y * plane.width + x] = sobel(plane, x, y);
            }
        }
        Self {
            components,
            width: plane.width,
        }
    }

    fn at(&self, x: usize, y: usize) -> (f32, f32) {
        self.components[y * self.width + x]
    }

    fn magnitude(&self, x: usize, y: usize) -> f32 {
        let (gx, gy) = self.at(x, y);
        gx.hypot(gy)
    }
}

/// The Sobel gradient at (`x`, `y`), which must not lie on the border.
fn sobel(plane: &Plane, x: usize, y: usize) -> (f32, f32) {
    let p = |dx: usize, dy: usize| plane.level(x + dx - 1, y + dy - 1);
    let gx = (p(2, 0) + 2.0 * p(2, 1) + p(2, 2)) - (p(0, 0) + 2.0 * p(0, 1) + p(0, 2));
    let gy = (p(0, 2) + 2.0 * p(1, 2) + p(2, 2)) - (p(0, 0) + 2.0 * p(1, 0) + p(2, 0));
    (gx, gy)
}

#[cfg(test)]
mod tests {
    use image::Luma;

    use super::*;

    /// A vertical step from `dark` to `bright` between columns 49 and 50,
    /// spread linearly over `ramp` pixels.
    fn ramp(ramp: u32, dark: u8, bright: u8) -> GrayImage {
        let start = 50 - ramp / 2;
        GrayImage::from_fn(100, 20, |x, _| {
            let rise = u32::from(bright - dark);
            let level = match (rise * x.saturating_sub(start).min(ramp)).checked_div(ramp) {
                Some(level) => level,
                None if x >= 50 => rise,
                None => 0,
            };
            Luma([dark + u8::try_from(level).unwrap()])
        })
    }

    fn widths(image: &GrayImage) -> Vec<f32> {
        let mut widths = Vec::new();
        find_edges(image, |edge| widths.push(edge.width));
        widths
    }

    #[test]
    fn a_hard_step_is_under_one_pixel_wide() {
        let widths = widths(&ramp(0, 50, 200));
        assert_eq!(widths.len(), 18, "one edge pixel per row off the border");
        assert!(widths.iter().all(|&w| (w - 0.8).abs() < 1e-3), "{widths:?}");
    }

    #[test]
    fn a_ramp_is_as_wide_as_it_is_long() {
        for ramp_width in [4, 8, 12] {
            let widths = widths(&ramp(ramp_width, 40, 220));
            let width = *widths.first().expect("an edge");
            let expected = 0.8 * f32::from(u16::try_from(ramp_width).unwrap());
            assert!(
                (width - expected).abs() <= 1.0,
                "ramp {ramp_width}: {width}"
            );
        }
    }

    #[test]
    fn the_edge_reports_its_contrast() {
        let mut contrasts = Vec::new();
        find_edges(&ramp(0, 50, 200), |edge| contrasts.push(edge.contrast));
        assert!(contrasts.iter().all(|&c| (c - 150.0).abs() < 1e-3));
    }

    #[test]
    fn a_falling_edge_is_measured_like_a_rising_one() {
        let mut image = ramp(6, 40, 220);
        image::imageops::flip_horizontal_in_place(&mut image);
        let widths = widths(&image);
        let width = *widths.first().expect("an edge");
        assert!((width - 4.8).abs() <= 1.0, "{widths:?}");
    }

    #[test]
    fn edges_are_measured_along_their_axis() {
        let mut axes = Vec::new();
        find_edges(&ramp(0, 50, 200), |edge| axes.push(edge.axis));
        assert!(axes.iter().all(|&axis| axis == Axis::Horizontal));
        let rotated = image::imageops::rotate90(&ramp(0, 50, 200));
        axes.clear();
        find_edges(&rotated, |edge| axes.push(edge.axis));
        assert!(!axes.is_empty() && axes.iter().all(|&axis| axis == Axis::Vertical));
    }

    #[test]
    fn the_width_between_10_and_90_percent_is_interpolated() {
        let mut levels = [0.0; 2 * MAX_WALK + 1];
        levels[..5].copy_from_slice(&[0.0, 0.0, 50.0, 100.0, 100.0]);
        let profile = Profile { levels, len: 5 };
        assert!((profile.rise_width() - 1.6).abs() < 1e-4);
        assert_eq!(Profile { levels, len: 1 }.rise_width(), 0.0);
        assert_eq!(Profile { levels, len: 0 }.rise_width(), 0.0);
    }

    #[test]
    fn a_weak_step_is_no_edge() {
        assert_eq!(widths(&ramp(0, 100, 110)), [0.0_f32; 0]);
    }

    #[test]
    fn a_uniform_image_has_no_edges() {
        assert_eq!(
            widths(&GrayImage::from_pixel(64, 64, Luma([128]))),
            [0.0_f32; 0]
        );
    }

    #[test]
    fn tiny_images_have_no_edges() {
        for (w, h) in [(0, 0), (1, 1), (2, 2), (3, 1), (1, 3)] {
            assert_eq!(widths(&GrayImage::new(w, h)), [0.0_f32; 0], "{w}×{h}");
        }
    }
}
