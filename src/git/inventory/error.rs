use std::fmt::{Display, Formatter};

use crate::git::GitError;

#[derive(Debug)]
pub enum InventoryError {
    Git(GitError),
    /// The temporary directory for the throwaway index could not be used.
    Scratch(std::io::Error),
    /// Git printed something this version does not understand.
    Malformed {
        what: &'static str,
        record: String,
    },
}

impl InventoryError {
    pub(super) fn malformed(what: &'static str, record: &[u8]) -> Self {
        Self::Malformed {
            what,
            record: record.escape_ascii().to_string(),
        }
    }
}

impl From<GitError> for InventoryError {
    fn from(error: GitError) -> Self {
        Self::Git(error)
    }
}

impl Display for InventoryError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Git(error) => error.fmt(f),
            Self::Scratch(error) => write!(
                f,
                "cannot use a temporary directory: {error}; check TMPDIR and free space"
            ),
            Self::Malformed { what, record } => write!(
                f,
                "cannot read Git's {what}: unexpected or cut off record \"{record}\"; \
                 run again, and check the Git version if it repeats"
            ),
        }
    }
}

impl std::error::Error for InventoryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Git(error) => error.source(),
            Self::Scratch(error) => Some(error),
            Self::Malformed { .. } => None,
        }
    }
}
