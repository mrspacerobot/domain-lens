//! Every path that differs anywhere between the baseline, `HEAD`, the index
//! and the working tree.
//!
//! Nothing here compares content itself: Git's object IDs decide what is equal,
//! after Git's own conversions, including configured `filter.*.clean`
//! programs, have been applied to working tree files.

mod content;
mod disk;
mod draft;
mod entry;
mod error;
mod labels;
mod listing;
mod private_dir;
mod records;
mod staging;
mod worktree;

use std::path::Path;

pub use content::CONTENT_LIMIT;
pub use entry::Entry;
pub use error::InventoryError;
pub use labels::{Label, NetChange, Undone};

use super::Git;
use crate::model::review::CommitId;

#[derive(Debug)]
pub struct Inventory {
    /// Sorted by path bytes.
    pub entries: Vec<Entry>,
    /// What could not be determined, in words for the developer.
    pub warnings: Vec<String>,
}

/// Lists what changed in the worktree at `root` since `base`.
///
/// This reads a live worktree: files that change while it runs can give a
/// mixture of old and new states.
pub fn inventory(
    git: &Git,
    root: &Path,
    base: &CommitId,
    head: &CommitId,
) -> Result<Inventory, InventoryError> {
    let git = git.at(root);
    let mut listing = listing::collect(&git, base, head)?;
    let worktree = worktree::read(&git, &listing)?;
    let drafts = draft::merge(&mut listing, worktree);
    Ok(Inventory {
        entries: entry::complete(&git, drafts)?,
        warnings: listing.warnings,
    })
}
