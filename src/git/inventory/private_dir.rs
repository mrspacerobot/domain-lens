//! A directory under the system's temporary directory that only this user can
//! read, removed on drop.

use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Names left behind by earlier runs are skipped, never reused.
const ATTEMPTS: u32 = 100;

pub(super) struct PrivateDir(PathBuf);

impl PrivateDir {
    pub fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        for _ in 0..ATTEMPTS {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("domain-lens-{}-{number}", std::process::id());
            let path = std::env::temp_dir().join(name);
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
