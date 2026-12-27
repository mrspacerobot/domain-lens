use std::fmt::{Display, Formatter};

use crate::model::text::{is_hex_bytes, validated_text};
use crate::source::RepoPath;

validated_text!(
    /// The exact path bytes Git reported, as lowercase hexadecimal.
    PathBytes,
    is_hex_bytes,
    "lowercase hexadecimal path bytes"
);

impl PathBytes {
    fn from_bytes(bytes: &[u8]) -> Self {
        Self(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let digit = |byte: u8| (byte as char).to_digit(16).expect("validated hex") as u8;
        let pairs = self.as_str().as_bytes().chunks_exact(2);
        pairs
            .map(|pair| digit(pair[0]) << 4 | digit(pair[1]))
            .collect()
    }
}

/// A path that is kept visible but cannot be linked. `display` is lossy and
/// must never be used to open a file; `raw_hex` tells such paths apart. The
/// reason always agrees with the bytes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "UnrepresentableWire", into = "UnrepresentableWire")]
pub struct UnrepresentablePath {
    display: String,
    raw_hex: PathBytes,
    reason: UnrepresentableReason,
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct UnrepresentableWire {
    display: String,
    raw_hex: PathBytes,
    reason: UnrepresentableReason,
}

#[derive(Debug, PartialEq, Eq)]
pub enum InventoryPathError {
    Empty,
    ReasonContradictsBytes,
}

impl Display for InventoryPathError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "a path needs at least one byte"),
            Self::ReasonContradictsBytes => {
                write!(
                    f,
                    "the unrepresentable reason does not match the path bytes"
                )
            }
        }
    }
}

impl std::error::Error for InventoryPathError {}

/// A path in the inventory, including one that contracts cannot link to.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum InventoryPath {
    Portable {
        path: RepoPath,
    },
    /// Kept so the change stays visible.
    Unrepresentable(UnrepresentablePath),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnrepresentableReason {
    NotUtf8,
    /// Valid UTF-8 that is not a portable path, for example one containing `\` or `:`.
    NotPortable,
}

/// Why these bytes cannot be a portable path, or the path if they can.
fn classify(bytes: &[u8]) -> Result<RepoPath, UnrepresentableReason> {
    let text = std::str::from_utf8(bytes).map_err(|_| UnrepresentableReason::NotUtf8)?;
    RepoPath::new(text).map_err(|_| UnrepresentableReason::NotPortable)
}

impl UnrepresentablePath {
    pub fn display(&self) -> &str {
        &self.display
    }

    pub fn raw_hex(&self) -> &PathBytes {
        &self.raw_hex
    }

    pub fn reason(&self) -> UnrepresentableReason {
        self.reason
    }
}

impl TryFrom<UnrepresentableWire> for UnrepresentablePath {
    type Error = InventoryPathError;

    fn try_from(wire: UnrepresentableWire) -> Result<Self, Self::Error> {
        if classify(&wire.raw_hex.to_bytes()).err() != Some(wire.reason) {
            return Err(InventoryPathError::ReasonContradictsBytes);
        }
        Ok(Self {
            display: wire.display,
            raw_hex: wire.raw_hex,
            reason: wire.reason,
        })
    }
}

impl From<UnrepresentablePath> for UnrepresentableWire {
    fn from(path: UnrepresentablePath) -> Self {
        Self {
            display: path.display,
            raw_hex: path.raw_hex,
            reason: path.reason,
        }
    }
}

impl InventoryPath {
    /// Builds the right case from the path bytes Git reports.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, InventoryPathError> {
        if bytes.is_empty() {
            return Err(InventoryPathError::Empty);
        }
        Ok(match classify(bytes) {
            Ok(path) => Self::Portable { path },
            Err(reason) => Self::Unrepresentable(UnrepresentablePath {
                display: String::from_utf8_lossy(bytes).into_owned(),
                raw_hex: PathBytes::from_bytes(bytes),
                reason,
            }),
        })
    }

    /// The linkable path, if this one can be expressed portably.
    pub fn portable(&self) -> Option<&RepoPath> {
        match self {
            Self::Portable { path } => Some(path),
            Self::Unrepresentable(_) => None,
        }
    }
}
