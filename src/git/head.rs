//! Reading the branch and its commit as they were at one moment.
//!
//! Git reads them in separate commands, so a switch can happen in between. A
//! named branch's commit is resolved through the ref that was read, never
//! through `HEAD` again. For a detached `HEAD` there is no such ref, so the
//! files Git replaces on every switch are compared before and after, and the
//! reading is repeated if they changed.

use std::fs;
use std::path::{Path, PathBuf};

use super::Git;
use super::context::{ContextError, directory_path, read_head};
use crate::model::review::{BranchState, CommitId};

const ATTEMPTS: u32 = 3;

/// `HEAD` in both ref formats: a file, or a table list that the `reftable`
/// format replaces while its `HEAD` file stays unchanged.
const HEAD_FILES: [&str; 2] = ["HEAD", "reftable/tables.list"];

/// The branch and commit of the runner's worktree, read without a switch.
pub(super) fn settled_head(git: &Git) -> Result<(BranchState, CommitId), ContextError> {
    let git_dir = directory_path(git, "--git-dir")?;
    for _ in 0..ATTEMPTS {
        let before = stamps(&git_dir);
        let read = read_head(git);
        if stamps(&git_dir) == before {
            return read;
        }
    }
    Err(ContextError::HeadMoving)
}

fn stamps(git_dir: &Path) -> [Option<Stamp>; 2] {
    HEAD_FILES.map(|file| stamp(git_dir.join(file)))
}

/// What tells a replaced file from the one before it.
#[cfg(unix)]
type Stamp = (u64, u64, i64, i64, i64, i64);

#[cfg(unix)]
fn stamp(path: PathBuf) -> Option<Stamp> {
    use std::os::unix::fs::MetadataExt;
    let file = fs::metadata(path).ok()?;
    Some((
        file.dev(),
        file.ino(),
        file.mtime(),
        file.mtime_nsec(),
        file.ctime(),
        file.ctime_nsec(),
    ))
}

#[cfg(not(unix))]
type Stamp = (u64, std::time::SystemTime);

#[cfg(not(unix))]
fn stamp(path: PathBuf) -> Option<Stamp> {
    let file = fs::metadata(path).ok()?;
    Some((file.len(), file.modified().ok()?))
}
