//! What the tool records when it accepts a flow. An agent payload is one field
//! of this envelope and cannot supply any of the others.

use crate::model::flow::FlowDocument;
use crate::model::review::{CommitId, FileState, ReviewContext, SnapshotId};
use crate::model::text::{is_present, validated_text};
use crate::model::{SchemaVersion, VersionedDocument};

validated_text!(
    /// Opaque identifier of an accepted revision.
    RevisionId,
    is_present,
    "a non-blank revision ID"
);

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptedRevision {
    pub schema_version: SchemaVersion<AcceptedRevision>,
    pub revision_id: RevisionId,
    /// What had to be current for this publication to succeed.
    pub expected: ExpectedRevision,
    pub context: ReviewContext,
    pub snapshot: AcceptedSnapshot,
    /// Every changed path, whether or not the flow shows it.
    pub inventory: Vec<FileState>,
    pub producer: Producer,
    pub accepted_at_unix_seconds: u64,
    pub flow: FlowDocument,
}

impl VersionedDocument for AcceptedRevision {
    const FAMILY: &'static str = "accepted revision";
    const VERSION: u32 = 1;
}

/// The snapshot a revision was accepted against. Its context is the envelope's.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptedSnapshot {
    pub snapshot_id: SnapshotId,
    pub head: CommitId,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExpectedRevision {
    FirstPublication {},
    Existing { revision_id: RevisionId },
}

/// Provenance only. It is never a cache key or proof of who changed a file.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Producer {
    pub harness: Option<String>,
    pub agent: Option<String>,
}

/// Whether an explanation still describes the source. Only tool checks may
/// establish `Current`, so this appears in no payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    Missing,
    Current,
    Stale,
    Incomplete,
    Unknown,
}
