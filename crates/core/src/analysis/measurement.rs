//! The result of measuring one photo, as the analysis pass stores it.

use std::path::Path;

use super::prepare::{PrepareError, prepare};
use super::sharpness::{EdgeWidth, edge_width};
use crate::decode::DecodeError;

/// What measuring a photo gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Measurement {
    /// The photo's edge width (see [`edge_width`]).
    Judged(EdgeWidth),
    /// The photo cannot be judged: too few edges, an image (or a RAW
    /// file's preview) too small, or a file that does not decode. It counts
    /// as measured, so it is not measured again while it stays the same.
    Unjudged,
}

impl Measurement {
    /// The edge width, if the photo was judged.
    #[must_use]
    pub fn width(self) -> Option<EdgeWidth> {
        match self {
            Self::Judged(width) => Some(width),
            Self::Unjudged => None,
        }
    }
}

impl From<Option<EdgeWidth>> for Measurement {
    fn from(width: Option<EdgeWidth>) -> Self {
        width.map_or(Self::Unjudged, Self::Judged)
    }
}

/// The file could not be read (gone, a drive unplugged, no permission):
/// unlike an undecodable file, it may well be readable later, so it is not
/// stored as [`Measurement::Unjudged`].
#[derive(Debug, thiserror::Error)]
#[error("cannot read {path} for measuring")]
pub struct Unreadable {
    /// The photo.
    pub path: std::path::PathBuf,
    /// Underlying error.
    #[source]
    pub source: std::io::Error,
}

/// Measures the photo at `path`.
///
/// # Errors
///
/// [`Unreadable`] if the file cannot be read now; a file that is read but
/// does not decode gives [`Measurement::Unjudged`].
pub fn measure(path: &Path) -> Result<Measurement, Unreadable> {
    match prepare(path) {
        Ok(image) => Ok(edge_width(&image).into()),
        Err(PrepareError::Decode(DecodeError::Io { path, source })) => {
            Err(Unreadable { path, source })
        }
        Err(
            PrepareError::Decode(DecodeError::Image { .. } | DecodeError::Raw { .. })
            | PrepareError::PreviewTooSmall { .. },
        ) => Ok(Measurement::Unjudged),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_unreadable_not_unjudged() {
        let dir = tempfile::tempdir().unwrap();
        let result = measure(&dir.path().join("gone.jpg"));
        assert!(result.is_err());
    }

    #[test]
    fn a_file_that_does_not_decode_is_unjudged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.jpg");
        std::fs::write(&path, b"not a jpeg").unwrap();
        assert_eq!(measure(&path).unwrap(), Measurement::Unjudged);
    }

    #[test]
    fn a_small_image_is_unjudged() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/exif/no-exif.jpg");
        assert_eq!(measure(&fixture).unwrap(), Measurement::Unjudged);
    }

    #[test]
    fn the_width_is_kept_when_judged() {
        let width = EdgeWidth::from(150);
        assert_eq!(Measurement::from(Some(width)).width(), Some(width));
        assert_eq!(Measurement::from(None).width(), None);
    }
}
