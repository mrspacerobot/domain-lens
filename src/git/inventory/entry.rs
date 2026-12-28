//! Turns drafts into the contract's file states.

use std::collections::BTreeSet;

use super::content::{self, Classified, Content};
use super::draft::{At, Draft, IndexReading, Reading};
use super::error::InventoryError;
use super::records::Stored;
use crate::git::Git;
use crate::model::NonBlankText;
use crate::model::review::{
    Conflict, ContentId, ContentKind, FileMode, FileState, FileVersion, IndexState, InventoryPath,
    Stage,
};

/// One changed file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    state: FileState,
    too_large: bool,
}

impl Entry {
    pub fn state(&self) -> &FileState {
        &self.state
    }

    /// Whether some version is over [`super::CONTENT_LIMIT`], so it counts as
    /// binary without having been examined.
    pub fn is_too_large(&self) -> bool {
        self.too_large
    }
}

/// Drafts with nothing present, which a disappearing file can leave, are
/// dropped.
pub(super) fn complete(git: &Git, drafts: Vec<Draft>) -> Result<Vec<Entry>, InventoryError> {
    let blobs: BTreeSet<String> = drafts.iter().flat_map(blob_ids).collect();
    let blobs: Vec<String> = blobs.into_iter().collect();
    let classified = content::of_blobs(git, &blobs)?;
    let entries = drafts
        .into_iter()
        .map(|draft| Builder::new(&classified).entry(draft));
    entries.filter_map(Result::transpose).collect()
}

fn blob_ids(draft: &Draft) -> impl Iterator<Item = String> {
    let index = draft.index.iter().flat_map(|at| match &at.reading {
        IndexReading::Staged(reading) => vec![reading],
        IndexReading::Conflicted(sides) => sides.iter().flatten().collect(),
    });
    let others = [&draft.base, &draft.head, &draft.worktree];
    let others = others.into_iter().flatten().map(|at| &at.reading);
    others.chain(index).filter_map(|reading| match reading {
        Reading::Blob(stored) if stored.mode != FileMode::Submodule => Some(stored.oid.clone()),
        _ => None,
    })
}

struct Builder<'a> {
    classified: &'a Classified,
    too_large: bool,
}

impl<'a> Builder<'a> {
    fn new(classified: &'a Classified) -> Self {
        Self {
            classified,
            too_large: false,
        }
    }

    fn entry(mut self, draft: Draft) -> Result<Option<Entry>, InventoryError> {
        let base = self.stage(draft.base)?;
        let head = self.stage(draft.head)?;
        let index = self.index(draft.index)?;
        let worktree = self.stage(draft.worktree)?;
        let too_large = self.too_large;
        let state = FileState::new(base, head, index, worktree).ok();
        Ok(state.map(|state| Entry { state, too_large }))
    }

    fn stage(&mut self, at: Option<At<Reading>>) -> Result<Stage, InventoryError> {
        match at {
            Some(At { path, reading }) => self.version(inventory_path(&path)?, reading),
            None => Ok(Stage::Absent {}),
        }
    }

    fn index(&mut self, at: Option<At<IndexReading>>) -> Result<IndexState, InventoryError> {
        let Some(At { path, reading }) = at else {
            return Ok(IndexState::Absent {});
        };
        let path = inventory_path(&path)?;
        match reading {
            IndexReading::Staged(reading) => Ok(match self.version(path, reading)? {
                Stage::Absent {} => IndexState::Absent {},
                Stage::Present { file } => IndexState::Present { file },
                Stage::Unreadable { path, reason } => IndexState::Unreadable { path, reason },
            }),
            IndexReading::Conflicted(sides) => self.conflict(&path, sides),
        }
    }

    fn conflict(
        &mut self,
        path: &InventoryPath,
        sides: [Option<Reading>; 3],
    ) -> Result<IndexState, InventoryError> {
        let [ancestor, ours, theirs] = sides.map(|side| match side {
            Some(reading) => self.version(path.clone(), reading),
            None => Ok(Stage::Absent {}),
        });
        let conflict = Conflict::new(ancestor?, ours?, theirs?)
            .map_err(|_| InventoryError::malformed("index listing", b"empty conflict"))?;
        Ok(IndexState::Conflicted(conflict))
    }

    fn version(&mut self, path: InventoryPath, reading: Reading) -> Result<Stage, InventoryError> {
        let (stored, content) = match reading {
            Reading::Disk(stored, content) => (stored, Ok(content)),
            Reading::Blob(stored) => {
                let content = self.stored_content(&stored);
                (stored, content)
            }
            Reading::Unreadable(reason) => return Ok(Stage::Unreadable { path, reason }),
        };
        let content = match content {
            Ok(content) => content,
            Err(reason) => return Ok(Stage::Unreadable { path, reason }),
        };
        let file = FileVersion {
            path,
            content_id: ContentId::new(stored.oid).expect("Git's object IDs are not blank"),
            mode: stored.mode,
            content: self.kind(content),
        };
        Ok(Stage::Present { file })
    }

    fn stored_content(&self, stored: &Stored) -> Result<Content, NonBlankText> {
        match self.classified.get(&stored.oid) {
            Some(content) => content.clone(),
            // Submodule commits are not blobs; Git shows them as a line of text.
            None => Ok(Content::Text),
        }
    }

    fn kind(&mut self, content: Content) -> ContentKind {
        match content {
            Content::Text => ContentKind::Text,
            Content::Binary => ContentKind::Binary,
            Content::UnsupportedEncoding => ContentKind::UnsupportedEncoding,
            Content::TooLarge => {
                self.too_large = true;
                ContentKind::Binary
            }
        }
    }
}

fn inventory_path(bytes: &[u8]) -> Result<InventoryPath, InventoryError> {
    InventoryPath::from_bytes(bytes).map_err(|_| InventoryError::malformed("path", bytes))
}
