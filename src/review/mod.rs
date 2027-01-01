//! Opening a review: which worktree, which target, and which fixed baseline.

mod identity;
mod open;
mod selection;

pub use open::{
    BaselineStatus, OpenRequest, OpenedReview, ReviewError, SelectionStatus, StaleBaseline,
    open_review,
};
pub use selection::{Selection, SelectionError, SelectionStore};
