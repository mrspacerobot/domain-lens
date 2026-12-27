//! SHA-256 identifiers that separate processes derive alike.
//!
//! Every field is preceded by its length, so different field lists never
//! produce the same input. `docs/contracts/` describes the encoding.

use sha2::{Digest, Sha256};

use crate::model::review::{BranchState, CommitId, ContextId, Repository, TargetRef, Worktree};

/// The name of the selection file for one repository, worktree and branch.
pub(super) fn selection_key(repository: &Repository, worktree: &Worktree) -> String {
    let [root, kind, branch] = worktree_fields(worktree);
    digest(&[
        "domain-lens selection v1",
        repository.common_dir.as_str(),
        root,
        kind,
        branch,
    ])
}

pub(super) fn context_id(
    repository: &Repository,
    worktree: &Worktree,
    target: &TargetRef,
    baseline: &CommitId,
) -> ContextId {
    let [root, kind, branch] = worktree_fields(worktree);
    let hex = digest(&[
        "domain-lens context v1",
        repository.common_dir.as_str(),
        root,
        kind,
        branch,
        target.as_str(),
        baseline.as_str(),
    ]);
    ContextId::new(hex).expect("a hex digest is not blank")
}

fn worktree_fields(worktree: &Worktree) -> [&str; 3] {
    let (kind, branch) = match &worktree.branch {
        BranchState::Named { name } => ("named", name.as_str()),
        BranchState::Detached {} => ("detached", ""),
    };
    [worktree.root.as_str(), kind, branch]
}

fn digest(fields: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for field in fields {
        hasher.update((field.len() as u64).to_be_bytes());
        hasher.update(field.as_bytes());
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
