//! What adopting `a2ui-rs` leaves the prototype to write: from a message the
//! host has already gated (size, `createSurface` only, no `/facts`) to the
//! items the renderer draws. Kept small to measure the glue.

use a2ui_prototype::decode::{Item, TextSource};
use a2ui_prototype::safe_text::AgentText;
use a2ui_rs::catalog::Catalog;
use a2ui_rs::resolution::{LocalFunctions, ResolvedComponent};
use a2ui_rs::validation::{MessageProcessor, ValidationConfig};
use serde_json::Value;

/// `Err` is the reason to show the default review instead of the layout.
pub fn layout(message: &Value, catalog: &Value) -> Result<Vec<Item>, String> {
    let say = |error: &dyn std::fmt::Display| error.to_string();
    let mut processor = MessageProcessor::new(ValidationConfig::default());
    let catalog = Catalog::from_document(catalog.clone()).map_err(|e| say(&e))?;
    processor.add_catalog(catalog).map_err(|e| say(&e))?;
    processor.apply_json(message).map_err(|e| say(&e))?;
    let surface = message["createSurface"]["surfaceId"].as_str().unwrap_or("");
    let functions = LocalFunctions::default();
    let tree = processor.resolve_components(surface, &functions);
    let root = tree
        .map_err(|e| say(&e))?
        .ok_or("the surface has no root")?;
    let mut items = Vec::new();
    collect(&root, &mut items);
    Ok(items)
}

fn collect(node: &ResolvedComponent, items: &mut Vec<Item>) {
    let id = AgentText::name(&node.id);
    match node.component.as_str() {
        "Text" => items.push(Item::Text {
            id,
            source: TextSource::Literal(shown(&node.properties["text"])),
        }),
        "ReviewFlags" => items.push(Item::Flags { id }),
        _ => node.children.iter().for_each(|child| collect(child, items)),
    }
}

fn shown(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}
