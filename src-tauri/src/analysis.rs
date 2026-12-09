//! The analysis pass of the shown folder: measures the photos of its series
//! in the background on one thread, once the folder's scan and EXIF pass
//! are done, and tells the windows how far it is and when marks may have
//! changed.
//!
//! The pass is woken by everything that can change what it measures: the
//! folder ready ([`ready`]), a change of gap ([`set_gap`]), an edit or undo
//! ([`wake`]), the viewer's series asked for first ([`prioritize_analysis`]),
//! the cache back after a move (its EXIF pass ends with [`ready`]) or
//! emptied ([`wake`]).

pub mod host;
mod thread;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use sito_core::analysis::Measurement;
use sito_core::series::DEFAULT_MAX_GAP;
use tauri::{AppHandle, Manager};

use crate::scan::state::Generation;

pub use thread::start;

/// Event with the [`AnalysisProgressDto`] of the pass, about once a second.
pub const ANALYSIS_PROGRESS: &str = "analysis-progress";

/// Event with the scan id whose focus marks may have changed: new
/// measurements are stored (at most every two seconds), or the pass ended.
pub const FOCUS_MARKS_CHANGED: &str = "focus-marks-changed";

/// Progress of the pass, as sent to the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisProgressDto {
    /// The scan whose photos are measured.
    pub scan_id: u64,
    /// Series photos measured, including those measured before.
    pub done: usize,
    /// Series photos at the gap in use.
    pub total: usize,
}

/// The folder whose photos the pass measures: a scan whose EXIF pass is
/// done, and the opening or refresh it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ready {
    /// The scan.
    pub scan_id: u64,
    /// Its opening or refresh; a later one stops the pass.
    pub generation: Generation,
}

/// What the pass thread is asked to do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Work {
    ready: Ready,
    /// Whether to remove the measurements of photos the cache no longer
    /// knows first (after a complete scan).
    clean: bool,
}

/// What the pass is told, behind one lock.
#[derive(Debug)]
struct Control {
    ready: Option<Ready>,
    clean: bool,
    /// The gap the windows show series at.
    gap: Duration,
    /// Id (in the ready scan) of the photo whose series goes first.
    priority: Option<usize>,
    /// Set by every wake-up, cleared once the pass has seen it.
    changed: bool,
}

impl Default for Control {
    fn default() -> Self {
        Self {
            ready: None,
            clean: false,
            gap: DEFAULT_MAX_GAP,
            priority: None,
            changed: false,
        }
    }
}

/// Measurements the pass of a scan could not store, by path.
#[derive(Debug, Default)]
struct Unstored {
    scan_id: u64,
    measurements: HashMap<PathBuf, Measurement>,
}

/// The pass's controls, shared by the commands and the pass thread.
#[derive(Debug, Default)]
pub struct AnalysisState {
    control: Mutex<Control>,
    woken: Condvar,
    /// Kept apart from `control`, so reading marks never holds up the pass.
    unstored: Mutex<Unstored>,
}

impl AnalysisState {
    fn lock(&self) -> MutexGuard<'_, Control> {
        // Only plain values are kept, so a poisoned lock is safe to use.
        self.control.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records a change and wakes the pass thread.
    fn change(&self, mut control: MutexGuard<'_, Control>) {
        control.changed = true;
        drop(control);
        self.woken.notify_all();
    }

    /// The folder `ready` has its EXIF pass done: measure its series photos.
    fn set_ready(&self, ready: Ready) {
        let mut control = self.lock();
        if control.ready.map(|r| r.scan_id) != Some(ready.scan_id) {
            control.priority = None;
        }
        control.ready = Some(ready);
        control.clean = true;
        self.change(control);
    }

    /// Something changed that may change what is measured.
    pub fn wake(&self) {
        self.change(self.lock());
    }

    /// The windows show series at `gap` now.
    pub fn set_gap(&self, gap: Duration) {
        let mut control = self.lock();
        if control.gap != gap {
            control.gap = gap;
            self.change(control);
        }
    }

    /// Measures the series of photo `id` first.
    pub fn prioritize(&self, id: usize) {
        let mut control = self.lock();
        if control.priority != Some(id) {
            control.priority = Some(id);
            self.change(control);
        }
    }

    /// The gap the windows show series at.
    pub fn gap(&self) -> Duration {
        self.lock().gap
    }

    /// The photo whose series goes first.
    pub fn priority(&self) -> Option<usize> {
        self.lock().priority
    }

    /// Whether something changed since the last call (or since
    /// [`Self::wait_for_work`]); clears it.
    pub fn take_change(&self) -> bool {
        std::mem::take(&mut self.lock().changed)
    }

    /// Records the measurements the pass of `scan_id` could not store (see
    /// [`sito_core::analysis::Pass::unstored`]), replacing earlier ones.
    pub fn set_unstored(&self, scan_id: u64, measurements: &HashMap<PathBuf, Measurement>) {
        // Usually empty or a handful of photos, so copied whole.
        *self.unstored.lock().unwrap_or_else(PoisonError::into_inner) = Unstored {
            scan_id,
            measurements: measurements.clone(),
        };
    }

    /// The measurements of scan `scan_id` that are not stored, by path.
    pub fn unstored(&self, scan_id: u64) -> HashMap<PathBuf, Measurement> {
        let unstored = self.unstored.lock().unwrap_or_else(PoisonError::into_inner);
        if unstored.scan_id == scan_id {
            unstored.measurements.clone()
        } else {
            HashMap::new()
        }
    }

    /// Waits until something changed while a folder is ready.
    fn wait_for_work(&self) -> Work {
        let mut control = self.lock();
        loop {
            if let Some(ready) = control.ready.filter(|_| control.changed) {
                control.changed = false;
                let clean = std::mem::take(&mut control.clean);
                return Work { ready, clean };
            }
            control = self
                .woken
                .wait(control)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// The EXIF pass of scan `scan_id` (of `generation`) is done: its photos
/// can be measured.
pub fn ready(app: &AppHandle, scan_id: u64, generation: Generation) {
    app.state::<AnalysisState>().set_ready(Ready {
        scan_id,
        generation,
    });
}

/// Wakes the pass after a change that may change what it measures (an
/// edit, an undo, the photo cache emptied).
pub fn wake(app: &AppHandle) {
    app.state::<AnalysisState>().wake();
}

/// The windows show series at `gap` now.
pub fn set_gap(app: &AppHandle, gap: Duration) {
    app.state::<AnalysisState>().set_gap(gap);
}

/// Measures the series of photo `id` of the shown folder next (the one the
/// viewer shows), if it is not measured yet.
// Tauri injects `State` by value into commands.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn prioritize_analysis(id: usize, state: tauri::State<'_, AnalysisState>) {
    state.prioritize(id);
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::scan::state::AppState;

    fn ready_scan(scan_id: u64) -> Ready {
        Ready {
            scan_id,
            generation: AppState::default().latest_generation(),
        }
    }

    #[test]
    fn progress_serializes_in_camel_case() {
        let progress = AnalysisProgressDto {
            scan_id: 7,
            done: 1_234,
            total: 8_000,
        };
        assert_eq!(
            serde_json::to_value(progress).unwrap(),
            json!({ "scanId": 7, "done": 1234, "total": 8000 })
        );
    }

    #[test]
    fn a_ready_folder_is_worked_on_and_cleaned_once() {
        let state = AnalysisState::default();
        state.set_ready(ready_scan(1));

        assert_eq!(
            state.wait_for_work(),
            Work {
                ready: ready_scan(1),
                clean: true,
            }
        );
        state.wake();
        assert_eq!(
            state.wait_for_work(),
            Work {
                ready: ready_scan(1),
                clean: false,
            }
        );
    }

    #[test]
    fn a_wake_up_is_seen_once() {
        let state = AnalysisState::default();
        assert!(!state.take_change());
        state.wake();
        assert!(state.take_change());
        assert!(!state.take_change());
    }

    #[test]
    fn only_a_new_gap_or_priority_wakes_the_pass() {
        let state = AnalysisState::default();
        state.set_gap(DEFAULT_MAX_GAP);
        assert!(!state.take_change());
        state.set_gap(Duration::from_secs(30));
        assert!(state.take_change());
        assert_eq!(state.gap(), Duration::from_secs(30));

        state.prioritize(4);
        assert!(state.take_change());
        state.prioritize(4);
        assert!(!state.take_change());
        assert_eq!(state.priority(), Some(4));
    }

    #[test]
    fn a_new_folder_forgets_the_priority_of_the_old_one() {
        let state = AnalysisState::default();
        state.set_ready(ready_scan(1));
        state.prioritize(4);
        state.set_ready(ready_scan(1));
        assert_eq!(state.priority(), Some(4));

        state.set_ready(ready_scan(2));

        assert_eq!(state.priority(), None);
    }

    #[test]
    fn unstored_measurements_belong_to_their_scan() {
        let state = AnalysisState::default();
        let measurements = HashMap::from([(PathBuf::from("/g/a.jpg"), Measurement::Unjudged)]);
        assert!(state.unstored(1).is_empty());

        state.set_unstored(1, &measurements);

        assert_eq!(state.unstored(1), measurements);
        assert!(state.unstored(2).is_empty());
        state.set_unstored(2, &HashMap::new());
        assert!(state.unstored(1).is_empty());
    }

    #[test]
    fn the_pass_thread_waits_for_a_ready_folder() {
        let state = std::sync::Arc::new(AnalysisState::default());
        state.wake();
        let (sent, received) = std::sync::mpsc::channel();
        let waiter = {
            let state = std::sync::Arc::clone(&state);
            std::thread::spawn(move || sent.send(state.wait_for_work()).unwrap())
        };

        assert!(received.recv_timeout(Duration::from_millis(50)).is_err());
        state.set_ready(ready_scan(3));

        let work = received.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(work.ready.scan_id, 3);
        waiter.join().unwrap();
    }
}
