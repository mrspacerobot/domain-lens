//! What is at a path in the working tree, without following symlinks.

use std::fs::Metadata;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::records::file_mode;
use crate::git::context::os_string;
use crate::model::review::FileMode;

/// What a path is on disk, before its content is identified.
pub(super) enum Kind {
    Absent,
    File(FileMode),
    Symlink,
    Repository,
    Directory,
}

pub(super) fn probe(root: &Path, path: &[u8]) -> std::io::Result<Kind> {
    let path = absolute(root, path);
    // A file behind a replaced or symlinked directory is not this path.
    if !parents_are_directories(root, &path)? {
        return Ok(Kind::Absent);
    }
    let Some(metadata) = metadata(&path)? else {
        return Ok(Kind::Absent);
    };
    kind(&path, &metadata)
}

fn kind(path: &Path, metadata: &Metadata) -> std::io::Result<Kind> {
    let file_type = metadata.file_type();
    if file_type.is_symlink() {
        Ok(Kind::Symlink)
    } else if file_type.is_file() {
        Ok(Kind::File(mode_on_disk(metadata)))
    } else if !file_type.is_dir() {
        Err(std::io::Error::other("not a file, symlink or directory"))
    } else if path.join(".git").symlink_metadata().is_ok() {
        Ok(Kind::Repository)
    } else {
        Ok(Kind::Directory)
    }
}

fn parents_are_directories(root: &Path, path: &Path) -> std::io::Result<bool> {
    let parents = path
        .ancestors()
        .skip(1)
        .take_while(|parent| *parent != root);
    for parent in parents {
        if !metadata(parent)?.is_some_and(|found| found.is_dir()) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `None` when nothing is there. Symlinks are not followed.
fn metadata(path: &Path) -> std::io::Result<Option<Metadata>> {
    match path.symlink_metadata() {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if is_missing(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

fn is_missing(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

#[cfg(unix)]
fn mode_on_disk(metadata: &Metadata) -> FileMode {
    use std::os::unix::fs::MetadataExt;
    file_mode(metadata.mode()).unwrap_or(FileMode::Regular)
}

#[cfg(not(unix))]
fn mode_on_disk(_: &Metadata) -> FileMode {
    FileMode::Regular
}

pub(super) fn absolute(root: &Path, path: &[u8]) -> PathBuf {
    root.join(os_string(path))
}
