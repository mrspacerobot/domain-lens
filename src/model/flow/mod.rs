//! Flow document, schema version 2: the `dataModel` an A2UI surface carries.
//!
//! This is the one agent-supplied family. It rejects unknown fields, so a
//! payload cannot write `facts` or claim tool-owned identity.

mod document;
mod edge;
mod flag;
mod node;

pub use document::{Flow, FlowDocument, FlowId, System, SystemId, SystemKind};
pub use edge::{
    Confidence, Edge, EdgeError, EdgeKind, Evidence, Output, Support, TypeText, TypedInput,
};
pub use flag::{Flag, FlagError, FlagId, FlagKind, FlagLevel, FlagOrigin, FlagTarget, Reason};
pub use node::{Node, NodeError, NodeId, NodeLocation, NodeRole};
