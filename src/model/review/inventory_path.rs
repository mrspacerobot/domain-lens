use crate::model::text::{is_hex_bytes, validated_text};
use crate::source::RepoPath;

validated_text!(
    /// The exact path bytes Git reported, as lowercase hexadecimal.
    PathBytes,
    is_hex_bytes,
    "lowercase hexadecimal path bytes"
);

/// A path in the inventory, including one that contracts cannot link to.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum InventoryPath {
    Portable {
        path: RepoPath,
    },
    /// Kept so the change stays visible. `display` is lossy and must never be
    /// used to open a file; `raw_hex` tells such paths apart.
    Unrepresentable {
        display: String,
        raw_hex: PathBytes,
        reason: UnrepresentableReason,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnrepresentableReason {
    NotUtf8,
    /// Valid UTF-8 that is not a portable path, for example one containing `\` or `:`.
    NotPortable,
}

impl InventoryPath {
    /// The linkable path, if this one can be expressed portably.
    pub fn portable(&self) -> Option<&RepoPath> {
        match self {
            Self::Portable { path } => Some(path),
            Self::Unrepresentable { .. } => None,
        }
    }
}
