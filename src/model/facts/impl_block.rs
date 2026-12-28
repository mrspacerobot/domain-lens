use std::fmt::{Display, Formatter};

use crate::source::SourceCodeRange;

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ImplBlock {
    pub range: SourceCodeRange,
    /// This block's generic parameters and `where` predicates, as written.
    pub type_parameters: Vec<String>,
}

/// At least one block, all from one file, in source order.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "Vec<ImplBlock>", into = "Vec<ImplBlock>")]
pub struct ImplBlocks {
    first: ImplBlock,
    more: Vec<ImplBlock>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ImplBlocksError {
    Empty,
    NotInSourceOrder,
}

impl Display for ImplBlocksError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "an implementation needs at least one block"),
            Self::NotInSourceOrder => {
                write!(
                    f,
                    "implementation blocks must be in source order in one file"
                )
            }
        }
    }
}

impl std::error::Error for ImplBlocksError {}

impl ImplBlocks {
    pub fn first(&self) -> &ImplBlock {
        &self.first
    }

    pub fn iter(&self) -> impl Iterator<Item = &ImplBlock> {
        std::iter::once(&self.first).chain(&self.more)
    }
}

impl TryFrom<Vec<ImplBlock>> for ImplBlocks {
    type Error = ImplBlocksError;

    fn try_from(blocks: Vec<ImplBlock>) -> Result<Self, Self::Error> {
        if !blocks.windows(2).all(|pair| follows(&pair[0], &pair[1])) {
            return Err(ImplBlocksError::NotInSourceOrder);
        }
        let mut blocks = blocks.into_iter();
        let first = blocks.next().ok_or(ImplBlocksError::Empty)?;
        let more = blocks.collect();
        Ok(Self { first, more })
    }
}

/// Ranges have no columns, so blocks can share the line where one ends and the
/// next starts.
fn follows(earlier: &ImplBlock, later: &ImplBlock) -> bool {
    let (earlier, later) = (&earlier.range, &later.range);
    earlier.path() == later.path() && earlier.line_end() <= later.line_start()
}

impl From<ImplBlocks> for Vec<ImplBlock> {
    fn from(blocks: ImplBlocks) -> Self {
        std::iter::once(blocks.first).chain(blocks.more).collect()
    }
}
