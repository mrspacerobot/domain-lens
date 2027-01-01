//! `a2ui-base` 0.3.1: message processing. The crate's terminal renderer,
//! `a2ui-tui`, is not built here: it needs the system library libchafa.

use a2ui_base::message_processor::MessageProcessor;
use a2ui_base::model::data_context::DataContext;
use a2ui_base::model::data_model::DataModel;
use a2ui_base::protocol::common_types::DynamicString;
use a2ui_base::validate::ValidationConfig;
use serde_json::{Value, json};
use std::collections::HashMap;

pub fn probe(message: &Value) {
    let mut processor =
        MessageProcessor::new(Vec::new()).with_validation(ValidationConfig::default());
    let parsed = MessageProcessor::parse_message(&message.to_string());
    let outcome = parsed.and_then(|parsed| processor.process_message(parsed));
    if let Err(error) = outcome {
        return println!("  a2ui: {error}");
    }
    let report = processor.drain_validation();
    println!("  a2ui: accepts; diagnostics: {report:?}");
}

/// What a `Text` bound to `/label` shows, for each spelling of a binding.
pub fn probe_bindings() {
    let data = DataModel::from_value(json!({"label": "Ski report request"}));
    let functions = HashMap::new();
    let context = DataContext::new(&data, &functions);
    for key in ["@path", "path"] {
        let shown = serde_json::from_value::<DynamicString>(json!({ key: "/label" }))
            .map(|binding| context.resolve_dynamic_string(&binding));
        println!("  a2ui-base resolves {{\"{key}\": \"/label\"}}: {shown:?}");
    }
}
