//! The applicable cases of the upstream A2UI conformance suite (see
//! `spec/SOURCE.md`). Every case is either run or listed below with a reason,
//! so a new upstream case fails this test until someone decides.
//!
//! The suite assumes a full message processor and arbitrary catalogs. What runs
//! here is our envelope check, component graph check and reserved-key rule.
//! The merging of `updateComponents` is done by this harness, not the
//! prototype.

use std::collections::BTreeMap;

use a2ui_prototype::decode::{binding, envelope, graph};
use a2ui_prototype::safe_text::AgentText;
use serde_json::{Map, Value};

const VALIDATOR: &str = include_str!("../spec/conformance/validator_v1_0.yaml");
const RESERVED: &str = include_str!("../spec/conformance/reserved_keys.yaml");

const CATALOG: &str = "needs a case-specific catalog schema (property, type or function rules)";
const TEMPLATE: &str = "list templates are out of scope";
const FUNCTIONS: &str = "functions are out of scope";
const DATA_UPDATE: &str = "updateDataModel is out of scope";
const IGNORED: &str = "GAP: @metadata and @accessibility contents are ignored, not validated";
const PROCESSOR: &str = "needs a message processor that unescapes literal keys";

/// Cases of `validator_v1_0.yaml` that are not run.
const SKIPPED: &[(&str, &str)] = &[
    ("test_custom_catalog_1_0", CATALOG),
    ("test_v10_unknown_component_type", CATALOG),
    ("test_v10_unknown_component_property", CATALOG),
    ("test_v10_topology_template_child_reachable", TEMPLATE),
    (
        "test_v10_topology_template_dangling_reference_error",
        TEMPLATE,
    ),
    ("test_v10_child_list_template_missing_path_error", TEMPLATE),
    (
        "test_v10_child_list_template_rejects_at_path_error",
        TEMPLATE,
    ),
    (
        "test_v10_topology_structured_array_item_dangling_child_error",
        CATALOG,
    ),
    (
        "test_v10_topology_component_id_array_dangling_reference_error",
        CATALOG,
    ),
    (
        "test_v10_topology_component_id_array_child_reachable",
        CATALOG,
    ),
    (
        "test_v10_topology_component_id_array_partial_dangling_reference_error",
        CATALOG,
    ),
    (
        "test_v10_topology_component_id_array_circular_reference_error",
        CATALOG,
    ),
    ("test_v10_unknown_nested_function", FUNCTIONS),
    (
        "test_v10_function_argument_schema_mismatch_error",
        FUNCTIONS,
    ),
    (
        "test_v10_nested_function_calls_within_global_depth",
        FUNCTIONS,
    ),
    (
        "test_v10_nested_function_calls_at_global_depth_limit",
        FUNCTIONS,
    ),
    (
        "test_v10_nested_function_calls_past_global_depth_error",
        FUNCTIONS,
    ),
    ("test_v10_agent_only_function_in_binding_error", FUNCTIONS),
    ("test_v10_agent_only_function_in_action_error", FUNCTIONS),
    (
        "test_v10_agent_only_function_cross_catalog_and_nested_error",
        FUNCTIONS,
    ),
    ("test_v10_invalid_json_pointer_path_error", DATA_UPDATE),
    ("test_v10_update_data_model_invalid_path_error", DATA_UPDATE),
    (
        "test_v10_data_model_nesting_depth_limit_exceeded_error",
        DATA_UPDATE,
    ),
    (
        "test_v10_validate_at_prefixed_component_envelope_mixins",
        CATALOG,
    ),
    (
        "test_v10_validate_at_checks_on_non_checkable_component_error",
        CATALOG,
    ),
    (
        "test_v10_validate_component_envelope_conflict_at_and_bare_error",
        CATALOG,
    ),
    (
        "test_v10_validate_component_metadata_invalid_extension_key_error",
        IGNORED,
    ),
];

fn cases(yaml: &str) -> Vec<Value> {
    serde_yaml_ng::from_str(yaml).expect("conformance YAML")
}

fn name(case: &Value) -> &str {
    case["name"].as_str().expect("a case name")
}

type Surfaces = BTreeMap<String, Map<String, Value>>;

/// Whether anything in one step is a problem, keeping components by surface.
fn step_fails(messages: &[Value], surfaces: &mut Surfaces) -> bool {
    let mut failed = false;
    for message in messages {
        failed |= message_fails(message, surfaces);
    }
    let touched = messages.iter().filter_map(surface_id);
    for id in touched.collect::<std::collections::BTreeSet<_>>() {
        failed |= surfaces.get(id).is_some_and(graph_fails);
    }
    failed
}

fn body(message: &Value) -> Option<&Value> {
    message
        .get("createSurface")
        .or(message.get("updateComponents"))
}

fn surface_id(message: &Value) -> Option<&str> {
    body(message)?["surfaceId"].as_str()
}

fn message_fails(message: &Value, surfaces: &mut Surfaces) -> bool {
    let is_update = message.as_object().is_some_and(|m| {
        m.len() == 2 && m["version"] == "1.0" && m.contains_key("updateComponents")
    });
    if !is_update && envelope::parse(&message.to_string()).is_err() {
        return true;
    }
    let list = body(message).and_then(|body| body["components"].as_array());
    let Some(list) = list else { return false };
    let kept = surfaces
        .entry(surface_id(message).unwrap_or("").to_owned())
        .or_default();
    for component in list {
        let id = component["id"].as_str().unwrap_or("").to_owned();
        kept.insert(id, component.clone());
    }
    graph::index(list).is_err() || list.iter().any(bad_binding)
}

fn bad_binding(component: &Value) -> bool {
    let id = AgentText::name(component["id"].as_str().unwrap_or(""));
    let properties = component.as_object().into_iter().flat_map(Map::values);
    let mut bindings = properties.filter_map(|value| value.as_object());
    bindings.any(|object| object.contains_key("@path") && binding::path(&id, object).is_err())
}

fn graph_fails(list: &Map<String, Value>) -> bool {
    let list: Vec<Value> = list.values().cloned().collect();
    let Ok(components) = graph::index(&list) else {
        return true;
    };
    let nodes = graph::walk(&components, graph::common_children);
    nodes
        .iter()
        .any(|node| matches!(node, graph::Node::Broken(_)))
}

fn updates_data(step: &Value) -> bool {
    let messages = step["messages"].as_array().expect("messages");
    messages.iter().any(|m| m.get("updateDataModel").is_some())
}

#[test]
fn validator_v1_0() {
    let (mut run, mut steps, mut skipped_steps, mut wrong) = (0, 0, 0, Vec::new());
    for case in &cases(VALIDATOR) {
        if SKIPPED.iter().any(|(skipped, _)| *skipped == name(case)) {
            continue;
        }
        run += 1;
        let mut surfaces = Surfaces::new();
        for (at, step) in case["steps"].as_array().expect("steps").iter().enumerate() {
            if updates_data(step) {
                skipped_steps += 1;
                continue;
            }
            steps += 1;
            let messages = step["messages"].as_array().expect("messages");
            let expected = step.get("expectError").is_some();
            if step_fails(messages, &mut surfaces) != expected {
                wrong.push(format!(
                    "{} step {at}: expected error {expected}",
                    name(case)
                ));
            }
        }
    }
    println!(
        "validator_v1_0: {run} of {} cases run ({steps} steps, {skipped_steps} steps skipped: {DATA_UPDATE})",
        cases(VALIDATOR).len()
    );
    print_skips(SKIPPED);
    assert!(wrong.is_empty(), "{wrong:#?}");
    let names: Vec<_> = cases(VALIDATOR)
        .iter()
        .map(|c| name(c).to_owned())
        .collect();
    assert!(
        SKIPPED
            .iter()
            .all(|(skipped, _)| names.iter().any(|n| n == skipped))
    );
}

fn print_skips(skipped: &[(&str, &str)]) {
    for (case, reason) in skipped {
        println!("  skipped {case}: {reason}");
    }
}

/// Whether any property value in the payload uses a key the protocol reserves.
fn reserved_key_used(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(reserved_key_used),
        Value::Object(map) if map.len() == 1 && map.contains_key("@path") => false,
        Value::Object(map) => map
            .iter()
            .any(|(key, value)| binding::is_reserved(key) || reserved_key_used(value)),
        _ => false,
    }
}

const SKIPPED_RESERVED: &[(&str, &str)] = &[
    ("test_reserved_at_call_valid", FUNCTIONS),
    ("test_reserved_at_call_index", FUNCTIONS),
    ("test_escaped_doubled_at_unescaping", PROCESSOR),
    ("test_escaped_doubled_at_metadata_unescaping", PROCESSOR),
];

#[test]
fn reserved_keys() {
    let (mut run, mut wrong) = (0, Vec::new());
    for case in &cases(RESERVED) {
        if SKIPPED_RESERVED
            .iter()
            .any(|(skipped, _)| *skipped == name(case))
        {
            continue;
        }
        run += 1;
        let components = case["payload"][0]["createSurface"]["components"].as_array();
        let used = components.expect("components").iter().any(|component| {
            let mut properties = component.as_object().expect("object").clone();
            properties.retain(|key, _| !["id", "component"].contains(&key.as_str()));
            properties.values().any(reserved_key_used)
        });
        let expected = case.get("expectError").is_some();
        if used != expected {
            wrong.push(format!("{}: expected error {expected}", name(case)));
        }
    }
    println!(
        "reserved_keys: {run} of {} cases run",
        cases(RESERVED).len()
    );
    print_skips(SKIPPED_RESERVED);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
