//! The developer's chosen target and fixed baseline, kept outside the repository.
//!
//! This is a preference, not cache: cleaning cached flows must not remove it.

use std::fmt::{Display, Formatter};
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::identity::selection_key;
use crate::model::review::{CommitId, Repository, TargetRef, Worktree};
use crate::model::{DecodeError, SchemaVersion, VersionedDocument, decode};

/// The stored selection of one repository, worktree and branch.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub schema_version: SchemaVersion<Selection>,
    pub repository: Repository,
    pub worktree: Worktree,
    pub selected_target: TargetRef,
    pub resolved_baseline: CommitId,
}

impl VersionedDocument for Selection {
    const FAMILY: &'static str = "stored selection";
    const VERSION: u32 = 1;
}

/// Selection files below one state directory.
#[derive(Clone, Debug)]
pub struct SelectionStore {
    dir: PathBuf,
}

#[derive(Debug)]
pub enum SelectionError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    /// Unreadable or from an unsupported version. It is left as it is.
    Corrupt {
        path: PathBuf,
        source: DecodeError,
    },
    /// The file belongs to another repository, worktree or branch.
    Mismatch {
        path: PathBuf,
    },
}

impl SelectionStore {
    /// `state_dir` is Domain Lens's own state directory.
    pub fn new(state_dir: &Path) -> Self {
        Self {
            dir: state_dir.join("selections"),
        }
    }

    pub fn path(&self, repository: &Repository, worktree: &Worktree) -> PathBuf {
        let key = selection_key(repository, worktree);
        self.dir.join(format!("{key}.json"))
    }

    /// `None` when nothing was stored for exactly this identity.
    pub fn load(
        &self,
        repository: &Repository,
        worktree: &Worktree,
    ) -> Result<Option<Selection>, SelectionError> {
        let path = self.path(repository, worktree);
        let Some(text) = read(&path)? else {
            return Ok(None);
        };
        let selection: Selection = match decode(&text) {
            Ok(selection) => selection,
            Err(source) => return Err(SelectionError::Corrupt { path, source }),
        };
        if selection.repository != *repository || selection.worktree != *worktree {
            return Err(SelectionError::Mismatch { path });
        }
        Ok(Some(selection))
    }

    /// Replaces the file for the selection's identity in one step. Callers
    /// load first, so that an unreadable file is never replaced.
    pub fn save(&self, selection: &Selection) -> Result<(), SelectionError> {
        let path = self.path(&selection.repository, &selection.worktree);
        let mut text = serde_json::to_string_pretty(selection)
            .expect("a selection has only string keys and plain values");
        text.push('\n');
        create_private_dir(&self.dir)
            .and_then(|()| replace(&path, text.as_bytes()))
            .map_err(|source| SelectionError::Io { path, source })
    }
}

fn read(path: &Path) -> Result<Option<String>, SelectionError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(SelectionError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Writes a temporary file beside `path` and renames it over `path`.
fn replace(path: &Path, content: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let temporary = path.with_extension(format!("{}-{number}.tmp", std::process::id()));
    let mut file = create_private_file(&temporary)?;
    let written = file
        .write_all(content)
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        // Best effort: the original error is the one worth reporting.
        let _ = fs::remove_file(&temporary);
    }
    written?;
    sync_parent(path)
}

fn sync_parent(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(parent) if cfg!(unix) => File::open(parent)?.sync_all(),
        _ => Ok(()),
    }
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

fn create_private_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

impl Display for SelectionError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(f, "cannot access {}: {source}", path.display())
            }
            Self::Corrupt { path, source } => write!(
                f,
                "cannot read the stored selection: {source}\n\
                 It was left unchanged. Move or delete it, then choose a target again:\n  {}",
                path.display()
            ),
            Self::Mismatch { path } => write!(
                f,
                "the stored selection belongs to another repository, worktree or branch.\n\
                 It was left unchanged. Move or delete it, then choose a target again:\n  {}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for SelectionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Corrupt { source, .. } => Some(source),
            Self::Mismatch { .. } => None,
        }
    }
}
