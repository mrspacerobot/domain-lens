//! `a2ui-validation` and `a2ui-core` 0.3.0: schema validation against their
//! vendored 1.0 schemas. They have no renderer.

use std::collections::HashMap;

use a2ui_core::validation::validate_agent_message_v10_with_catalogs;
use a2ui_types::v10::agent_to_renderer::AgentToRendererMessage;

use a2ui_validation::v10::StableSchemaRegistry;
use serde_json::Value;

const CATALOG: &str = include_str!("../../catalog/review.json");

pub fn probe(message: &Value) {
    let catalog: Value = serde_json::from_str(CATALOG).expect("catalog is JSON");
    let registry = match StableSchemaRegistry::new().with_catalog(catalog.clone()) {
        Ok(registry) => registry,
        Err(errors) => {
            return println!(
                "  a2ui-validation: rejects our catalog: {}",
                errors[0].message
            );
        }
    };
    let surface_default = message
        .pointer("/createSurface/catalogId")
        .and_then(Value::as_str);
    let result = registry.validate_agent_to_renderer(
        message,
        surface_default,
        &|_| Some(catalog.clone()),
        "review",
    );
    match result {
        Ok(()) => println!("  a2ui-validation: accepts"),
        Err(errors) => println!("  a2ui-validation: {}", short(&errors[0].message)),
    }
}

/// The higher-level entry point, which also checks composition rules.
pub fn probe_core(message: &Value) {
    let catalog: Value = serde_json::from_str(CATALOG).expect("catalog is JSON");
    let id = catalog["catalogId"]
        .as_str()
        .expect("catalog has an ID")
        .to_owned();
    let catalogs = HashMap::from([(id, catalog)]);
    let result = serde_json::from_value::<AgentToRendererMessage>(message.clone())
        .map_err(|error| error.to_string())
        .and_then(|typed| {
            validate_agent_message_v10_with_catalogs(&typed, &catalogs, "review")
                .map_err(|error| error.to_string())
        });
    match result {
        Ok(()) => println!("  a2ui-core: accepts"),
        Err(error) => println!("  a2ui-core: {}", short(&error)),
    }
}

fn short(message: &str) -> String {
    message.chars().take(140).collect()
}
