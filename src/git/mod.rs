//! Read-only access to Git repositories through the Git CLI.

mod command;
mod context;
mod head;
mod inventory;

pub use command::{DiffCommand, Git, GitError, GitOutput, REMOVED_VARIABLES};
pub use context::{
    ContextError, TargetProblem, Workspace, commit_exists, discover, is_ancestor, merge_base,
    resolve_target,
};
pub use inventory::{
    CONTENT_LIMIT, Entry, Inventory, InventoryError, Label, NetChange, Undone, inventory,
};
