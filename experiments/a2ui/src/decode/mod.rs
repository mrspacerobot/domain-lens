//! The boundary for agent-written input. Nothing past here sees raw JSON.
//!
//! The envelope decides whether anything is trusted at all. The data model and
//! the layout are then checked separately, so a broken layout still leaves
//! valid flags to show.

pub mod binding;
pub mod catalog;
pub mod data;
pub mod envelope;
pub mod graph;

use domain_lens::model::flow::FlowDocument;

use crate::problem::Problem;

pub use catalog::{CATALOG_ID, Item, TextSource};

/// A surface that passed the envelope checks.
#[derive(Debug)]
pub struct Surface {
    /// The flow data, or why there is none to trust.
    pub data: Result<FlowDocument, Problem>,
    /// What the layout asks to show, top to bottom. Empty if it is unusable.
    pub items: Vec<Item>,
}

/// Decodes one `createSurface` message. An error means the whole surface is
/// rejected and nothing from it may be shown.
pub fn decode(json: &str) -> Result<Surface, Problem> {
    let created = envelope::parse(json)?;
    let data = data::decode(created.data_model.as_deref())?;
    let items = catalog::layout(&created);
    Ok(Surface { data, items })
}
