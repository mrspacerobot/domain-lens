use std::fmt::{Display, Formatter};

use super::InventoryPath;
use crate::model::text::{is_present, validated_text};

validated_text!(
    /// Identifies content bytes, such as a Git blob ID. Equal IDs mean equal bytes.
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
    Present { file: FileVersion },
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
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum IndexState {
    Absent {},
    Present {
        file: FileVersion,
    },
    /// The unmerged index stages. A side that deleted the file is absent.
    Conflicted {
        ancestor: Stage,
        ours: Stage,
        theirs: Stage,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum FileStateError {
    AbsentEverywhere,
}

impl Display for FileStateError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AbsentEverywhere => write!(f, "file state is absent in every representation"),
        }
    }
}

impl std::error::Error for FileStateError {}

impl Stage {
    pub fn file(&self) -> Option<&FileVersion> {
        match self {
            Self::Absent {} => None,
            Self::Present { file } => Some(file),
        }
    }
}

impl IndexState {
    fn first_file(&self) -> Option<&FileVersion> {
        match self {
            Self::Absent {} => None,
            Self::Present { file } => Some(file),
            Self::Conflicted {
                ancestor,
                ours,
                theirs,
            } => ours.file().or(theirs.file()).or(ancestor.file()),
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
        match state.newest_file() {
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

    /// The path to list the entry under: the most current representation that exists.
    pub fn path(&self) -> Option<&InventoryPath> {
        self.newest_file().map(|file| &file.path)
    }

    /// Present on disk and unknown to the index.
    pub fn is_untracked(&self) -> bool {
        matches!(self.index, IndexState::Absent {}) && self.worktree.file().is_some()
    }

    fn newest_file(&self) -> Option<&FileVersion> {
        self.worktree
            .file()
            .or_else(|| self.index.first_file())
            .or_else(|| self.head.file())
            .or_else(|| self.base.file())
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
