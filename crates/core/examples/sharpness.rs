//! Measures the edge width of every photo in a series of a folder (at the
//! default gap), without the app and without touching any cache, to tune
//! the measure and choose the drop threshold.
//!
//! ```text
//! cargo run --release -p sito-core --example sharpness -- <folder> [--json] [--threads N]
//! ```
//!
//! Prints one line per series photo, newest first: its edge width in pixels
//! (or why it has none), its series, its relative value (its width divided
//! by the narrowest of its series), the time to decode and to measure it,
//! and its path; with `--json`, one JSON object per line instead. Single
//! photos are not measured, as in the app. A summary (photos, share in
//! series, scan and measuring time, time per photo on one thread) goes to
//! standard error.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rayon::prelude::*;
use serde::Serialize;
use sito_core::analysis::{PrepareError, edge_width, prepare};
use sito_core::series::{DEFAULT_MAX_GAP, Pins, group};
use sito_core::timeline::{ExifInfo, Photo, build_timeline};

/// What the command line asks for.
struct Options {
    folder: PathBuf,
    json: bool,
    threads: Option<usize>,
}

/// Why a photo has no width.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Unjudged {
    /// Too few edges to judge.
    NoEdges,
    /// Below the minimum size (for a RAW file, its preview).
    TooSmall,
    /// Could not be decoded.
    Unreadable,
}

/// The measurement of one photo.
#[derive(Debug, Serialize)]
struct Measured {
    path: String,
    /// Edge width in pixels.
    edge_width: Option<f32>,
    unjudged: Option<Unjudged>,
    /// Index of the photo's series (newest series first) at the default gap.
    series: usize,
    /// The width divided by the narrowest width of the series.
    relative: Option<f32>,
    taken_at: String,
    camera: Option<String>,
    decode_ms: f64,
    measure_ms: f64,
    width: u32,
    height: u32,
}

fn main() -> ExitCode {
    let Some(options) = parse_args(std::env::args().skip(1)) else {
        eprintln!("usage: sharpness <folder> [--json] [--threads N]");
        return ExitCode::from(2);
    };
    if let Some(threads) = options.threads
        && let Err(error) = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global()
    {
        eprintln!("cannot set up {threads} threads: {error}");
        return ExitCode::FAILURE;
    }
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Option<Options> {
    let mut folder = None;
    let mut json = false;
    let mut threads = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--threads" => threads = Some(args.next()?.parse().ok()?),
            _ if folder.is_none() && !arg.starts_with("--") => folder = Some(PathBuf::from(arg)),
            _ => return None,
        }
    }
    Some(Options {
        folder: folder?,
        json,
        threads,
    })
}

fn run(options: &Options) -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let timeline = build_timeline(&options.folder, |_| {})?;
    let photos = &timeline.photos;
    let members: Vec<(usize, usize)> = group(photos, DEFAULT_MAX_GAP, &Pins::default())
        .iter()
        .enumerate()
        .flat_map(|(series, found)| found.members.iter().map(move |&member| (member, series)))
        .collect();
    let scanned = started.elapsed();
    eprintln!(
        "{} photos found in {:.1} s, {} in series, measuring…",
        photos.len(),
        scanned.as_secs_f64(),
        members.len()
    );

    let done = AtomicUsize::new(0);
    let mut measured: Vec<Measured> = members
        .par_iter()
        .filter_map(|&(member, series)| {
            let photo = photos.get(member)?;
            let measured = measure(photo, series);
            let count = done.fetch_add(1, Ordering::Relaxed) + 1;
            if count.is_multiple_of(100) {
                eprintln!("{count} of {}", members.len());
            }
            Some(measured)
        })
        .collect();
    set_relative(&mut measured);

    for photo in &measured {
        print_line(photo, options.json)?;
    }
    summarise(
        &measured,
        photos.len(),
        started.elapsed().saturating_sub(scanned),
    );
    Ok(())
}

/// Sets each judged photo's width relative to the narrowest of its series.
fn set_relative(measured: &mut [Measured]) {
    let mut narrowest: Vec<Option<f32>> = Vec::new();
    for photo in measured.iter() {
        if narrowest.len() <= photo.series {
            narrowest.resize(photo.series + 1, None);
        }
        if let (Some(slot), Some(width)) = (narrowest.get_mut(photo.series), photo.edge_width) {
            *slot = Some(slot.map_or(width, |least: f32| least.min(width)));
        }
    }
    for photo in measured {
        let least = narrowest.get(photo.series).copied().flatten();
        photo.relative = photo
            .edge_width
            .zip(least)
            .filter(|&(_, least)| least > 0.0)
            .map(|(width, least)| width / least);
    }
}

fn measure(photo: &Photo, series: usize) -> Measured {
    let start = Instant::now();
    let prepared = prepare(&photo.path);
    let decoded = start.elapsed();
    let (width, unjudged, (image_width, image_height)) = match &prepared {
        Ok(image) => match edge_width(image) {
            Some(width) => (Some(width.pixels()), None, image.dimensions()),
            None => (None, Some(Unjudged::NoEdges), image.dimensions()),
        },
        Err(PrepareError::PreviewTooSmall { .. }) => (None, Some(Unjudged::TooSmall), (0, 0)),
        Err(PrepareError::Decode(_)) => (None, Some(Unjudged::Unreadable), (0, 0)),
    };
    let camera = match &photo.exif {
        ExifInfo::Read { camera, .. } => camera.clone(),
        ExifInfo::Pending => None,
    };
    Measured {
        path: photo.path.to_string_lossy().into_owned(),
        edge_width: width,
        unjudged,
        series,
        relative: None,
        taken_at: photo.taken_at.format("%Y-%m-%d %H:%M:%S").to_string(),
        camera,
        decode_ms: millis(decoded),
        measure_ms: millis(start.elapsed().saturating_sub(decoded)),
        width: image_width,
        height: image_height,
    }
}

fn print_line(photo: &Measured, json: bool) -> serde_json::Result<()> {
    if json {
        println!("{}", serde_json::to_string(photo)?);
        return Ok(());
    }
    let width = match (photo.edge_width, photo.unjudged) {
        (Some(width), _) => format!("{width:.2}"),
        (None, Some(why)) => format!("{why:?}"),
        (None, None) => "-".to_owned(),
    };
    let relative = photo
        .relative
        .map_or_else(|| "-".to_owned(), |r| format!("{r:.2}"));
    println!(
        "{width:>10}\t{:>5}\t{relative:>5}\t{:>6.0} ms\t{:>4.0} ms\t{}",
        photo.series, photo.decode_ms, photo.measure_ms, photo.path
    );
    Ok(())
}

fn summarise(measured: &[Measured], photos: usize, wall: Duration) {
    let per_photo: f64 = measured
        .iter()
        .map(|m| m.decode_ms + m.measure_ms)
        .sum::<f64>()
        / f64::from(u32::try_from(measured.len().max(1)).unwrap_or(u32::MAX));
    let judged = measured.iter().filter(|m| m.edge_width.is_some()).count();
    let share = 100.0 * f64::from(u32::try_from(measured.len()).unwrap_or(u32::MAX))
        / f64::from(u32::try_from(photos.max(1)).unwrap_or(u32::MAX));
    eprintln!(
        "{} of {photos} photos in series ({share:.0} %), {judged} judged, measured in {:.1} s; \
         {per_photo:.0} ms per photo on one thread",
        measured.len(),
        wall.as_secs_f64()
    );
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}
