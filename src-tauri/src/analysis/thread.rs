//! The thread running the analysis pass: it sleeps until woken, then
//! measures what the queue holds, one batch at a time.

use std::thread;
use std::time::Instant;

use serde::Serialize;
use sito_core::analysis::{BatchEnd, Pass};
use tauri::{AppHandle, Emitter, Manager};

use super::host::{Event, Host, Services};
use super::{ANALYSIS_PROGRESS, AnalysisState, FOCUS_MARKS_CHANGED, Ready};
use crate::cache_settings::gate::CacheGate;
use crate::scan::photo_cache::PhotoCacheState;
use crate::scan::state::AppState;
use crate::thumbnails::Thumbnails;

/// Starts the pass thread; it lives as long as the app. Without it photos
/// are simply not measured.
pub fn start(app: AppHandle) {
    let started = thread::Builder::new()
        .name("analysis".to_owned())
        .spawn(move || run(&app));
    if let Err(err) = started {
        log::warn!("cannot start the analysis pass: {err}");
    }
}

/// Runs the pass each time it is woken with a folder ready. The pass of a
/// folder is kept while the folder stays shown, with what it measured but
/// could not store.
fn run(app: &AppHandle) {
    let control = app.state::<AnalysisState>();
    let mut current: Option<(u64, Pass)> = None;
    loop {
        let work = control.wait_for_work();
        let scans = app.state::<AppState>();
        if !scans.is_current(work.ready.scan_id) || !scans.is_latest(work.ready.generation) {
            continue;
        }
        if work.clean {
            let _share = app.state::<CacheGate>().inner().work();
            app.state::<PhotoCacheState>().clean_measurements();
        }
        let pass = match current.take() {
            Some((scan_id, pass)) if scan_id == work.ready.scan_id => pass,
            _ => Pass::default(),
        };
        let pass = current.insert((work.ready.scan_id, pass));
        run_pass(app, work.ready, &mut pass.1);
    }
}

/// Runs `pass` over the folder `ready` until it is done or stops, holding a
/// share of the cache gate per batch.
fn run_pass(app: &AppHandle, ready: Ready, pass: &mut Pass) {
    let gate = app.state::<CacheGate>();
    let thumbnails = app.state::<Thumbnails>();
    let thumbnails_idle = || thumbnails.is_idle();
    let services = Services {
        scans: &app.state::<AppState>(),
        cache: &app.state::<PhotoCacheState>(),
        control: &app.state::<AnalysisState>(),
        gate: &gate,
        thumbnails_idle: &thumbnails_idle,
    };
    let mut send = |event| match event {
        Event::Progress(progress) => emit(app, ANALYSIS_PROGRESS, progress),
        Event::MarksChanged(scan_id) => emit(app, FOCUS_MARKS_CHANGED, scan_id),
    };
    let mut host = Host::new(services, ready, &mut send);
    let started = Instant::now();
    let end = loop {
        let _share = gate.work();
        let end = pass.run_batch(&mut host);
        app.state::<AnalysisState>()
            .set_unstored(ready.scan_id, pass.unstored());
        match end {
            BatchEnd::More => {}
            end @ (BatchEnd::Done | BatchEnd::Stopped) => break end,
        }
    };
    host.finish();
    log::info!("analysis pass {end:?} after {:?}", started.elapsed());
}

fn emit(app: &AppHandle, event: &str, payload: impl Serialize + Clone) {
    if let Err(err) = app.emit(event, payload) {
        log::warn!("cannot send {event}: {err}");
    }
}
