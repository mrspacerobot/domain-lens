use std::fmt::{Display, Formatter};

use super::InventoryPath;
use crate::model::NonBlankText;
use crate::model::text::{is_present, validated_text};

validated_text!(
    /// Identifies content as Git stores it, such as a blob ID. A working file
    /// has the ID of the bytes `git add` would store, after line ending
    /// conversion and clean filters, so equal IDs do not mean equal bytes on
    /// disk.
    ContentId,
    is_present,
    "a non-blank content ID"
);

/// One inventory entry, keeping the four disk and Git representations apart.
///
/// Unsaved editor text is not a representation here. A rename is visible as
/// differing paths between representations.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "FileStateWire", into = "FileStateWire")]
pub struct FileState {
    base: Stage,
    head: Stage,
    index: IndexState,
    worktree: Stage,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum Stage {
    Absent {},
    Present {
        file: FileVersion,
    },
    /// Exists, but its content could not be read, so it has no content ID.
    Unreadable {
        path: InventoryPath,
        reason: NonBlankText,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileVersion {
    pub path: InventoryPath,
    pub content_id: ContentId,
    pub mode: FileMode,
    pub content: ContentKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileMode {
    Regular,
    Executable,
    Symlink,
    Submodule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    Text,
    Binary,
    UnsupportedEncoding,
    /// Nothing is claimed: a submodule, or content too large to look at.
    NotExamined,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum IndexState {
    Absent {},
    Present {
        file: FileVersion,
    },
    /// Listed in the index, but its content could not be read.
    Unreadable {
        path: InventoryPath,
        reason: NonBlankText,
    },
    Conflicted(Conflict),
}

/// The unmerged index stages. A side that deleted the file is absent, and at
/// least one side exists.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "ConflictWire", into = "ConflictWire")]
pub struct Conflict {
    ancestor: Box<Stage>,
    ours: Box<Stage>,
    theirs: Box<Stage>,
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct ConflictWire {
    ancestor: Stage,
    ours: Stage,
    theirs: Stage,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FileStateError {
    AbsentEverywhere,
    EmptyConflict,
}

impl Display for FileStateError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AbsentEverywhere => write!(f, "file state is absent in every representation"),
            Self::EmptyConflict => write!(f, "a conflict needs at least one side"),
        }
    }
}

impl std::error::Error for FileStateError {}

impl Stage {
    /// The readable content. `None` when absent or unreadable.
    pub fn file(&self) -> Option<&FileVersion> {
        match self {
            Self::Present { file } => Some(file),
            Self::Absent {} | Self::Unreadable { .. } => None,
        }
    }

    /// `None` only when the file does not exist here.
    pub fn path(&self) -> Option<&InventoryPath> {
        match self {
            Self::Absent {} => None,
            Self::Present { file } => Some(&file.path),
            Self::Unreadable { path, .. } => Some(path),
        }
    }
}

impl Conflict {
    pub fn new(ancestor: Stage, ours: Stage, theirs: Stage) -> Result<Self, FileStateError> {
        if [&ancestor, &ours, &theirs]
            .iter()
            .all(|s| s.path().is_none())
        {
            return Err(FileStateError::EmptyConflict);
        }
        Ok(Self {
            ancestor: Box::new(ancestor),
            ours: Box::new(ours),
            theirs: Box::new(theirs),
        })
    }

    pub fn ancestor(&self) -> &Stage {
        &self.ancestor
    }

    pub fn ours(&self) -> &Stage {
        &self.ours
    }

    pub fn theirs(&self) -> &Stage {
        &self.theirs
    }
}

impl TryFrom<ConflictWire> for Conflict {
    type Error = FileStateError;

    fn try_from(wire: ConflictWire) -> Result<Self, Self::Error> {
        Self::new(wire.ancestor, wire.ours, wire.theirs)
    }
}

impl From<Conflict> for ConflictWire {
    fn from(conflict: Conflict) -> Self {
        Self {
            ancestor: *conflict.ancestor,
            ours: *conflict.ours,
            theirs: *conflict.theirs,
        }
    }
}

impl IndexState {
    /// `None` only when the file is not in the index.
    pub fn path(&self) -> Option<&InventoryPath> {
        match self {
            Self::Absent {} => None,
            Self::Present { file } => Some(&file.path),
            Self::Unreadable { path, .. } => Some(path),
            Self::Conflicted(conflict) => (conflict.ours.path())
                .or_else(|| conflict.theirs.path())
                .or_else(|| conflict.ancestor.path()),
        }
    }
}

impl FileState {
    pub fn new(
        base: Stage,
        head: Stage,
        index: IndexState,
        worktree: Stage,
    ) -> Result<Self, FileStateError> {
        let state = Self {
            base,
            head,
            index,
            worktree,
        };
        match state.path() {
            Some(_) => Ok(state),
            None => Err(FileStateError::AbsentEverywhere),
        }
    }

    pub fn base(&self) -> &Stage {
        &self.base
    }

    pub fn head(&self) -> &Stage {
        &self.head
    }

    pub fn index(&self) -> &IndexState {
        &self.index
    }

    pub fn worktree(&self) -> &Stage {
        &self.worktree
    }

    /// The path to list the entry under: the most current representation that
    /// exists. `new` guarantees there is one.
    pub fn path(&self) -> Option<&InventoryPath> {
        self.worktree
            .path()
            .or_else(|| self.index.path())
            .or_else(|| self.head.path())
            .or_else(|| self.base.path())
    }

    /// Present on disk and unknown to the index.
    pub fn is_untracked(&self) -> bool {
        matches!(self.index, IndexState::Absent {}) && self.worktree.path().is_some()
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct FileStateWire {
    base: Stage,
    head: Stage,
    index: IndexState,
    worktree: Stage,
}

impl TryFrom<FileStateWire> for FileState {
    type Error = FileStateError;

    fn try_from(wire: FileStateWire) -> Result<Self, Self::Error> {
        Self::new(wire.base, wire.head, wire.index, wire.worktree)
    }
}

impl From<FileState> for FileStateWire {
    fn from(state: FileState) -> Self {
        Self {
            base: state.base,
            head: state.head,
            index: state.index,
            worktree: state.worktree,
        }
    }
}
