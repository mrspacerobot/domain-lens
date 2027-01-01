use crate::model::text::{is_commit_id, is_present, validated_text};
use crate::model::{SchemaVersion, VersionedDocument};

validated_text!(
    /// Opaque identifier of a review context.
    ContextId,
    is_present,
    "a non-blank context ID"
);
validated_text!(
    /// Opaque identifier of a captured snapshot.
    SnapshotId,
    is_present,
    "a non-blank snapshot ID"
);
validated_text!(
    /// A canonical absolute directory, in the host's own spelling.
    NativeDir,
    is_present,
    "a non-blank directory"
);
validated_text!(BranchName, is_present, "a non-blank branch name");
validated_text!(
    /// The ref the developer selected for comparison, as they named it.
    TargetRef,
    is_present,
    "a non-blank target ref"
);
validated_text!(
    CommitId,
    is_commit_id,
    "a full lowercase hexadecimal commit ID"
);

/// Which worktree is reviewed and what it is compared against.
///
/// `HEAD` is absent on purpose: it moves without changing the baseline, so it
/// is recorded with each snapshot.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewContext {
    pub schema_version: SchemaVersion<ReviewContext>,
    pub context_id: ContextId,
    pub repository: Repository,
    pub worktree: Worktree,
    pub selected_target: TargetRef,
    pub resolved_baseline: CommitId,
}

impl VersionedDocument for ReviewContext {
    const FAMILY: &'static str = "review context";
    const VERSION: u32 = 1;
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    /// Canonical shared Git directory.
    pub common_dir: NativeDir,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Worktree {
    pub root: NativeDir,
    pub branch: BranchState,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum BranchState {
    Named { name: BranchName },
    Detached {},
}

/// Names a snapshot. Holding one says nothing about whether it is still current.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotRef {
    pub context_id: ContextId,
    pub snapshot_id: SnapshotId,
}
