//! Image analysis of single photos: measures computed from a photo's pixels
//! alone, comparable between photos (see `docs/domain/` once a measure
//! ships). Every measure works on the same prepared grayscale image (see
//! [`prepare`]), so a photo is decoded once for all of them.
//!
//! The analysis pass measures the photos of series in the background
//! ([`queue`], [`pass`]) and keeps the results in the photo cache
//! ([`store`]).

mod edges;
pub mod measurement;
pub mod pass;
pub mod prepare;
pub mod queue;
pub mod sharpness;
pub mod store;
mod tiles;

pub use measurement::{Measurement, Unreadable, measure};
pub use pass::{BatchEnd, Interrupt, Pass, PassHost, Progress, Snapshot};
pub use prepare::{MEASURE_EDGE, MIN_MEASURE_EDGE, PrepareError, normalise, prepare};
pub use queue::SeriesPhotos;
pub use sharpness::{EdgeWidth, edge_width};
pub use store::is_storable;
