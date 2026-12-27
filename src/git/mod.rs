//! Read-only access to Git repositories through the Git CLI.

mod command;

pub use command::{DiffCommand, Git, GitError, GitOutput};
