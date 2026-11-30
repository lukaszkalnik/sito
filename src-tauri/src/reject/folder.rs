//! Rejecting into the rejected subfolder of the photo's folder, and moving
//! the photo back from there.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use sito_core::actions::ActionLog;
use sito_core::reject::{self, FileMove};
use sito_core::scan::RejectedDirName;

use super::{log_failed, move_failed};
use crate::error::CommandError;

/// Moves the photo at `path` and its other files into its folder's rejected
/// folder (a new one is named `new_dir`), logging the move first, and returns
/// the name of the rejected folder it went into (as it is on disk, which may
/// be another language's or letter case than `new_dir`). A folder created for
/// it is added to `created_dirs`.
pub(super) fn reject(
    log: &ActionLog,
    path: &Path,
    new_dir: RejectedDirName,
    created_dirs: &mut HashSet<PathBuf>,
) -> Result<String, CommandError> {
    let rejected = reject::prepare(path, new_dir).map_err(move_failed)?;
    // Logged before the move, so a crash in between never leaves an untracked
    // move; undo skips an entry whose photo never arrived.
    let action = log
        .record_reject(path, &rejected.path, &rejected.extra)
        .map_err(|err| {
            reject::abandon(&rejected);
            log_failed(&err)
        })?;
    if let Err(err) = reject::complete(path, &rejected) {
        if let Err(err) = log.forget(action) {
            log::warn!("cannot remove the log entry of a failed move: {err}");
        }
        return Err(move_failed(err));
    }
    let dir = rejected.path.parent().unwrap_or(Path::new(""));
    if rejected.created_dir {
        created_dirs.insert(dir.to_path_buf());
    }
    Ok(super::file_name(dir))
}

/// Moves the photo at `to` in a rejected folder back to `from`, or under a free
/// name next to it if `from` is taken, and its other files `extra` back too;
/// returns where the photo went. The folder is removed once empty only if
/// it is in `created_dirs`.
pub(super) fn undo(
    from: &Path,
    to: &Path,
    extra: &[FileMove],
    created_dirs: &HashSet<PathBuf>,
) -> Result<PathBuf, CommandError> {
    let created_here = to.parent().is_some_and(|dir| created_dirs.contains(dir));
    let restored = reject::restore(to, from, extra, created_here).map_err(move_failed)?;
    for err in restored.errors {
        log::warn!("photo restored, but not this file of it: {err}");
    }
    Ok(restored.path)
}
