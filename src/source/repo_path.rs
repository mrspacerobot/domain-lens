use super::SourceCodeRangeError;
use super::portable_path::is_invalid_portable_text;

/// A repository-relative, `/`-separated path without navigation segments.
///
/// The check is lexical and the same on every host. It does not show that the
/// file exists or that a symlink keeps it inside the worktree.
#[derive(
    Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Deserialize, serde::Serialize,
)]
#[serde(try_from = "String", into = "String")]
pub struct RepoPath(String);

impl RepoPath {
    pub fn new(path: impl Into<String>) -> Result<Self, SourceCodeRangeError> {
        let path = path.into();
        if is_invalid_portable_text(&path) {
            return Err(SourceCodeRangeError::InvalidPath);
        }
        Ok(Self(path))
    }

    /// For text that the caller has already validated as a portable path.
    pub(super) fn from_checked(path: String) -> Self {
        Self(path)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RepoPath {
    type Error = SourceCodeRangeError;

    fn try_from(path: String) -> Result<Self, Self::Error> {
        Self::new(path)
    }
}

impl From<RepoPath> for String {
    fn from(path: RepoPath) -> Self {
        path.0
    }
}
