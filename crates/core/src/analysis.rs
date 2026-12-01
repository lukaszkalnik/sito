//! Image analysis of single photos: measures computed from a photo's pixels
//! alone, comparable between photos (see `docs/domain/` once a measure
//! ships). Every measure works on the same prepared grayscale image (see
//! [`prepare`]), so a photo is decoded once for all of them.

mod edges;
pub mod prepare;
pub mod sharpness;
mod tiles;

pub use prepare::{MEASURE_EDGE, MIN_MEASURE_EDGE, PrepareError, normalise, prepare};
pub use sharpness::{Sharpness, SharpnessOutOfRange, sharpness};
