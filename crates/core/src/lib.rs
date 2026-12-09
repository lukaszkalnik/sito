//! Core pipeline of Sito.
//!
//! This crate contains the pure logic (scanning, grouping, analysis, scoring,
//! storage and actions) and must not depend on Tauri or any UI code.

#![warn(missing_docs)]

pub mod accept;
pub mod actions;
pub mod analysis;
pub mod cache_dir;
pub mod decode;
pub mod dimensions;
pub mod display;
pub mod focus;
mod limited_read;
mod long_path;
pub mod metadata;
pub mod moved;
pub mod navigation;
pub mod photo_cache;
pub mod raw;
pub mod reject;
pub mod scan;
pub mod series;
pub mod settings;
pub mod takeout;
pub mod thumbnail;
pub mod tiff;
pub mod timeline;
pub mod trash;
