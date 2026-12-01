//! Measures how sharp every photo of a folder is, without the app and
//! without touching any cache, to tune the measure and choose the blur
//! threshold.
//!
//! ```text
//! cargo run --release -p sito-core --example sharpness -- <folder> [--json] [--threads N]
//! ```
//!
//! Prints one line per photo, newest first: its score (0–100, or why it has
//! none), its series at the default gap, the time to decode and to measure
//! it, and its path; with `--json`, one JSON object per line instead. A
//! summary (photo count, wall time, time per photo on one thread) goes to
//! standard error.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rayon::prelude::*;
use serde::Serialize;
use sito_core::analysis::{PrepareError, prepare, sharpness};
use sito_core::series::{DEFAULT_MAX_GAP, Pins, group};
use sito_core::timeline::build_timeline;

/// What the command line asks for.
struct Options {
    folder: PathBuf,
    json: bool,
    threads: Option<usize>,
}

/// Why a photo has no score.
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
    score: Option<u8>,
    unjudged: Option<Unjudged>,
    /// Index of the photo's series (newest series first) at the default gap.
    series: Option<usize>,
    taken_at: String,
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
    let mut series_of = vec![None; photos.len()];
    for (index, series) in group(photos, DEFAULT_MAX_GAP, &Pins::default())
        .iter()
        .enumerate()
    {
        for &member in &series.members {
            if let Some(slot) = series_of.get_mut(member) {
                *slot = Some(index);
            }
        }
    }
    eprintln!("{} photos found, measuring…", photos.len());

    let done = AtomicUsize::new(0);
    let measured: Vec<Measured> = photos
        .par_iter()
        .zip(series_of)
        .map(|(photo, series)| {
            let mut measured = measure(&photo.path);
            measured.series = series;
            measured.taken_at = photo.taken_at.format("%Y-%m-%d %H:%M:%S").to_string();
            let count = done.fetch_add(1, Ordering::Relaxed) + 1;
            if count.is_multiple_of(100) {
                eprintln!("{count} of {}", photos.len());
            }
            measured
        })
        .collect();

    for photo in &measured {
        print_line(photo, options.json)?;
    }
    summarise(&measured, started.elapsed());
    Ok(())
}

fn measure(path: &Path) -> Measured {
    let start = Instant::now();
    let prepared = prepare(path);
    let decoded = start.elapsed();
    let (score, unjudged, (width, height)) = match &prepared {
        Ok(image) => match sharpness(image) {
            Some(score) => (Some(score.value()), None, image.dimensions()),
            None => (None, Some(Unjudged::NoEdges), image.dimensions()),
        },
        Err(PrepareError::PreviewTooSmall { .. }) => (None, Some(Unjudged::TooSmall), (0, 0)),
        Err(PrepareError::Decode(_)) => (None, Some(Unjudged::Unreadable), (0, 0)),
    };
    Measured {
        path: path.to_string_lossy().into_owned(),
        score,
        unjudged,
        series: None,
        taken_at: String::new(),
        decode_ms: millis(decoded),
        measure_ms: millis(start.elapsed().saturating_sub(decoded)),
        width,
        height,
    }
}

fn print_line(photo: &Measured, json: bool) -> serde_json::Result<()> {
    if json {
        println!("{}", serde_json::to_string(photo)?);
        return Ok(());
    }
    let score = match (photo.score, photo.unjudged) {
        (Some(score), _) => score.to_string(),
        (None, Some(why)) => format!("{why:?}"),
        (None, None) => "-".to_owned(),
    };
    let series = photo
        .series
        .map_or_else(|| "-".to_owned(), |s| s.to_string());
    println!(
        "{score:>9}\t{series:>5}\t{:>6.0} ms\t{:>4.0} ms\t{}",
        photo.decode_ms, photo.measure_ms, photo.path
    );
    Ok(())
}

fn summarise(measured: &[Measured], wall: Duration) {
    let per_photo: f64 = measured
        .iter()
        .map(|m| m.decode_ms + m.measure_ms)
        .sum::<f64>()
        / f64::from(u32::try_from(measured.len().max(1)).unwrap_or(u32::MAX));
    let judged = measured.iter().filter(|m| m.score.is_some()).count();
    eprintln!(
        "{} photos ({judged} judged) in {:.1} s; {per_photo:.0} ms per photo on one thread",
        measured.len(),
        wall.as_secs_f64()
    );
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}
