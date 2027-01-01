//! One adapter per library: load the catalog, apply the message with every
//! check on, then resolve the tree where the library can.

use std::sync::Arc;

use serde_json::Value;

/// `Ok` says what was accepted; `Err` is the library's own message.
pub type Outcome = Result<String, String>;
pub type Library = (&'static str, fn(&str, &Value) -> Outcome);

pub const LIBRARIES: [Library; 8] = [
    ("own prototype", own),
    ("adapter", adapted),
    ("a2ui-runtime", runtime),
    ("a2ui-rs", a2ui_rs_),
    ("rho-a2ui", rho),
    ("a2ui-engine", engine),
    ("agent86-ui", agent86),
    ("ag-ui-a2ui", ag_ui),
];

fn value(json: &str) -> Result<Value, String> {
    serde_json::from_str(json).map_err(say)
}

fn say(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn own(json: &str, _: &Value) -> Outcome {
    use a2ui_prototype::{decode, resolve};
    let surface = decode::decode(json).map_err(|problem| format!("{problem:?}"))?;
    let view = resolve::resolve(&surface);
    let notices = view.blocks.iter().filter_map(|block| match block {
        resolve::Block::Notice(problem) => Some(format!("{problem:?}")),
        _ => None,
    });
    match notices.collect::<Vec<_>>().first() {
        Some(first) => Err(first.clone()),
        None => Ok(format!("{} blocks", view.blocks.len())),
    }
}

/// `a2ui-rs` behind the adapter: the items the renderer would get.
fn adapted(json: &str, catalog: &Value) -> Outcome {
    let items = crate::adapter::layout(&value(json)?, catalog)?;
    Ok(format!("{} items: {items:?}", items.len()))
}

fn runtime(json: &str, catalog: &Value) -> Outcome {
    use a2ui_runtime::{
        AgentMessage, Catalog, CatalogSet, FixedClock, MessageLimits, MessageProcessor,
    };
    let mut catalogs = CatalogSet::new();
    catalogs
        .insert(Catalog::from_json(catalog, None, None).map_err(say)?)
        .map_err(say)?;
    let clock = Arc::new(FixedClock::new(0));
    let mut processor = MessageProcessor::new(catalogs, clock).with_nodes(true);
    let message = AgentMessage::parse(json, &MessageLimits::default()).map_err(say)?;
    let outcome = processor.handle(&message).map_err(say)?;
    let root = processor.root("review").is_some();
    Ok(format!(
        "root node: {root}; {} errors",
        outcome.errors.len()
    ))
}

fn a2ui_rs_(json: &str, catalog: &Value) -> Outcome {
    use a2ui_rs::catalog::Catalog;
    use a2ui_rs::resolution::LocalFunctions;
    use a2ui_rs::validation::{MessageProcessor, ValidationConfig};
    let mut processor = MessageProcessor::new(ValidationConfig::default());
    processor
        .add_catalog(Catalog::from_document(catalog.clone()).map_err(say)?)
        .map_err(say)?;
    processor.apply_json(&value(json)?).map_err(say)?;
    let tree = processor.resolve_components("review", &LocalFunctions::default());
    Ok(format!("tree: {}", tree.map_err(say)?.is_some()))
}

fn rho(json: &str, catalog: &Value) -> Outcome {
    use rho_a2ui::{Catalog, Functions, MessageProcessor, Validation, ValidationConfig};
    let mut processor = MessageProcessor::new(Validation::Check(ValidationConfig::STRICT));
    let catalog = Catalog::from_json(catalog.clone()).map_err(say)?;
    processor
        .add_catalog(catalog, Functions::new())
        .map_err(say)?;
    let processed = processor.process(&value(json)?);
    match processed.errors().next() {
        Some(error) => Err(format!("{error:?}")),
        None => Ok(format!("{} changes", processed.changes.len())),
    }
}

fn engine(json: &str, catalog: &Value) -> Outcome {
    use a2ui_engine::prelude::{Catalog, MessageProcessor, MessageProcessorOptions};
    let catalog = Arc::new(Catalog::from_json(catalog).map_err(say)?);
    let processor = MessageProcessor::new(vec![catalog], MessageProcessorOptions::default());
    processor.process_json(json).map_err(say)?;
    Ok("applied".to_owned())
}

fn agent86(json: &str, catalog: &Value) -> Outcome {
    use agent86_ui::Catalog;
    use agent86_ui::runtime::Runtime;
    let catalog = Catalog::from_value(catalog.clone()).map_err(say)?;
    let mut runtime = Runtime::new([catalog]).map_err(say)?;
    let report = runtime.apply(&[value(json)?]);
    if !report.is_ok() {
        return Err(format!("{:?}", report));
    }
    Ok(format!("tree: {}", runtime.tree("review").is_some()))
}

fn ag_ui(json: &str, catalog: &Value) -> Outcome {
    use ag_ui_a2ui::Catalog;
    use ag_ui_a2ui::MessageProcessor;
    let mut processor = MessageProcessor::new();
    processor
        .register(Catalog::from_schema(catalog).map_err(say)?)
        .map_err(say)?;
    processor
        .process(&value(json)?)
        .map_err(|rejection| format!("{:?}", rejection.errors()))?;
    Ok("applied".to_owned())
}
