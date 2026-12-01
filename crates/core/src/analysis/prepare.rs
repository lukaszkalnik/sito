//! Turning a photo into the grayscale image every measure works on: a fixed
//! size, so edge widths mean the same for every photo.

use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{DynamicImage, GrayImage};

use crate::decode::{DecodeError, decode_photo};

/// Long edge, in pixels, photos are measured at. A 12 MP photo (4000 × 3000)
/// decodes at exactly this size with the JPEG decoder's 1/2 scaling.
pub const MEASURE_EDGE: u32 = 2000;

/// Shortest long edge, in pixels, a photo (or a RAW file's embedded preview)
/// must have to be measured: smaller images have lost the detail that
/// shows a slight miss of focus.
pub const MIN_MEASURE_EDGE: u32 = 1024;

/// Why a photo could not be prepared for measuring.
#[derive(Debug, thiserror::Error)]
pub enum PrepareError {
    /// The photo could not be read or decoded.
    #[error(transparent)]
    Decode(#[from] DecodeError),
    /// The decoded image (for a RAW file its embedded preview) is smaller
    /// than [`MIN_MEASURE_EDGE`] on its long edge.
    #[error("{path} is only {long_edge} px on its long edge")]
    PreviewTooSmall {
        /// The photo.
        path: PathBuf,
        /// Long edge of the decoded image, in pixels.
        long_edge: u32,
    },
}

/// The photo at `path` as a grayscale image with a long edge of
/// [`MEASURE_EDGE`] (or its own size, when smaller), decoded downscaled where
/// the format allows. EXIF orientation is not applied: the measures do not
/// depend on it.
///
/// # Errors
///
/// Fails if the photo cannot be decoded, or with
/// [`PrepareError::PreviewTooSmall`] if it is too small to measure.
pub fn prepare(path: &Path) -> Result<GrayImage, PrepareError> {
    let image = decode_photo(path, Some(MEASURE_EDGE))?;
    normalise(&image).ok_or_else(|| PrepareError::PreviewTooSmall {
        path: path.to_path_buf(),
        long_edge: image.width().max(image.height()),
    })
}

/// `image` in grayscale, scaled down to a long edge of [`MEASURE_EDGE`] if
/// larger; `None` if its long edge is below [`MIN_MEASURE_EDGE`].
#[must_use]
pub fn normalise(image: &DynamicImage) -> Option<GrayImage> {
    let long_edge = image.width().max(image.height());
    if long_edge < MIN_MEASURE_EDGE {
        return None;
    }
    let gray = image.to_luma8();
    if long_edge == MEASURE_EDGE {
        return Some(gray);
    }
    let (width, height) = crate::decode::fit_inside(gray.width(), gray.height(), MEASURE_EDGE);
    if (width, height) == gray.dimensions() {
        return Some(gray);
    }
    Some(imageops::resize(&gray, width, height, FilterType::Triangle))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32, height: u32) -> DynamicImage {
        DynamicImage::ImageLuma8(GrayImage::new(width, height))
    }

    #[test]
    fn large_images_are_scaled_to_the_measure_edge() {
        let gray = normalise(&image(4032, 3024)).unwrap();
        assert_eq!(gray.dimensions(), (2000, 1500));
        let portrait = normalise(&image(3000, 6000)).unwrap();
        assert_eq!(portrait.dimensions(), (1000, 2000));
    }

    #[test]
    fn images_at_or_below_the_measure_edge_keep_their_size() {
        assert_eq!(
            normalise(&image(2000, 1500)).unwrap().dimensions(),
            (2000, 1500)
        );
        assert_eq!(
            normalise(&image(1600, 1200)).unwrap().dimensions(),
            (1600, 1200)
        );
        assert_eq!(
            normalise(&image(1024, 10)).unwrap().dimensions(),
            (1024, 10)
        );
    }

    #[test]
    fn images_below_the_minimum_edge_are_refused() {
        assert!(normalise(&image(1023, 768)).is_none());
        assert!(normalise(&image(640, 1023)).is_none());
        assert!(normalise(&image(0, 0)).is_none());
    }

    #[test]
    fn colour_images_become_grayscale() {
        let rgb = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            1200,
            900,
            image::Rgb([255, 255, 255]),
        ));
        let gray = normalise(&rgb).unwrap();
        assert_eq!(gray.get_pixel(0, 0).0, [255]);
    }

    #[test]
    fn a_small_photo_file_is_too_small() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mały.jpg");
        image(800, 600).save(&path).unwrap();
        let error = prepare(&path).unwrap_err();
        assert!(
            matches!(error, PrepareError::PreviewTooSmall { long_edge: 800, .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_large_photo_file_decodes_downscaled() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("duże.jpg");
        image(4000, 3000).save(&path).unwrap();
        assert_eq!(prepare(&path).unwrap().dimensions(), (2000, 1500));
    }

    #[test]
    fn an_unreadable_file_fails_to_decode() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.jpg");
        std::fs::write(&path, b"not a jpeg").unwrap();
        assert!(matches!(prepare(&path), Err(PrepareError::Decode(_))));
    }
}
