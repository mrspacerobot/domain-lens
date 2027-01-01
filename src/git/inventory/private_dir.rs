//! A directory under the system's temporary directory that only this user can
//! read, removed on drop. Its path is absolute, so that it means the same to a
//! program run in another directory.

use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Names left behind by earlier runs are skipped, never reused.
const ATTEMPTS: u32 = 100;
/// Where the system's temporary directory is without `TMPDIR`.
const DEFAULT_TEMP_DIR: &str = "/tmp";

pub(super) struct PrivateDir(PathBuf);

impl PrivateDir {
    pub fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let parent = std::path::absolute(system_temp_dir())?;
        for _ in 0..ATTEMPTS {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("domain-lens-{}-{number}", std::process::id());
            let path = parent.join(name);
            match create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(std::io::Error::from(ErrorKind::AlreadyExists))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Whether it lies under `dir`, however either path is spelled.
    pub fn is_inside(&self, dir: &Path) -> std::io::Result<bool> {
        Ok(self.0.canonicalize()?.starts_with(dir.canonicalize()?))
    }
}

/// An empty `TMPDIR` names no directory, so it counts as unset.
fn system_temp_dir() -> PathBuf {
    let named = std::env::temp_dir();
    if named.as_os_str().is_empty() {
        PathBuf::from(DEFAULT_TEMP_DIR)
    } else {
        named
    }
}

fn create(path: &Path) -> std::io::Result<()> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

impl Drop for PrivateDir {
    fn drop(&mut self) {
        // Nothing to do about a failure: the next run takes another name.
        let _ = fs::remove_dir_all(&self.0);
    }
}
