use domain_lens::model::flow::{
    Confidence, FlagOrigin, FlagTarget, FlowDocument, NodeLocation, TypeText,
};
use domain_lens::model::{DecodeError, decode};
use serde_json::{Value, json};

const FLOW: &str = include_str!("../docs/contracts/examples/flow-v2.json");
const DEMO: &str = include_str!("../example-flow.json");
const DEMO_SOURCE: &str = include_str!("../examples/ski_flow.py");
const SPEC: &str = include_str!("../SPEC.md");

type Change = fn(&mut Value);

fn flow_with(change: impl FnOnce(&mut Value)) -> Result<FlowDocument, DecodeError> {
    let mut value: Value = serde_json::from_str(FLOW).expect("example is JSON");
    change(&mut value);
    decode(&value.to_string())
}

fn assert_rejected(cases: &[(&str, Change)]) {
    for (label, change) in cases {
        assert!(flow_with(change).is_err(), "should reject: {label}");
    }
}

fn remove(value: &mut Value, field: &str) {
    value
        .as_object_mut()
        .expect("an object")
        .remove(field)
        .expect("the field exists");
}

/// The `dataModel` of the SPEC section 6 message, exactly as written there.
fn spec_data_model() -> Value {
    let block = SPEC
        .split("```json")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .find(|block| block.contains("createSurface"))
        .expect("SPEC has an A2UI example");
    let message: Value = serde_json::from_str(block).expect("the SPEC example is JSON");
    message["createSurface"]["dataModel"].clone()
}

#[test]
fn spec_data_model_decodes_as_written() {
    let document: FlowDocument = decode(&spec_data_model().to_string()).expect("SPEC decodes");

    assert_eq!(document.flags[0].origin, FlagOrigin::ImplementingAgent);
    assert_eq!(document.flows[0].nodes.len(), 2);
    let support = &document.flows[0].edges[0].support;
    assert_eq!(support.confidence(), Confidence::Evidenced);
    assert_eq!(support.evidence().len(), 2);
}

#[test]
fn flow_document_round_trips() {
    let document: FlowDocument = decode(FLOW).expect("example decodes");
    let encoded = serde_json::to_string(&document).expect("flow encodes");

    assert_eq!(decode::<FlowDocument>(&encoded).unwrap(), document);
}

#[test]
fn the_demo_flow_matches_its_source() {
    let document: FlowDocument = decode(DEMO).expect("the demo decodes");
    let flow = &document.flows[0];
    let source: Vec<&str> = DEMO_SOURCE.lines().collect();

    assert_eq!((flow.nodes.len(), flow.edges.len()), (5, 8));
    assert_eq!(flow.nodes[0].location, NodeLocation::External);
    for node in &flow.nodes[1..] {
        let NodeLocation::Local { symbol, range } = &node.location else {
            panic!("{} has no source range", node.label);
        };
        assert_eq!(source[range.line_start() - 1], format!("class {symbol}:"));
        assert!(!source[range.line_end() - 1].is_empty());
        let after = source.get(range.line_end()).copied().unwrap_or_default();
        assert!(after.is_empty(), "{symbol} continues after its range");
    }
}

#[test]
fn node_locations_are_distinct() {
    let document: FlowDocument = decode(FLOW).expect("example decodes");
    let nodes = &document.flows[0].nodes;

    assert!(matches!(nodes[0].location, NodeLocation::Local { .. }));
    assert!(matches!(nodes[1].location, NodeLocation::SymbolOnly { .. }));
    assert_eq!(nodes[2].location, NodeLocation::External);
    assert_eq!(nodes[3].location, NodeLocation::Unavailable);
    assert_eq!(nodes[3].system, None);
}

#[test]
fn flags_can_target_a_path_without_a_node() {
    let document: FlowDocument = decode(FLOW).expect("example decodes");

    assert!(matches!(document.flags[1].target, FlagTarget::Path(_)));
}

#[test]
fn unknown_types_and_unknown_inputs_differ() {
    let document: FlowDocument = decode(FLOW).expect("example decodes");
    let edge = &document.flows[0].edges[0];
    assert_eq!(edge.output.as_ref().unwrap().type_text, TypeText::Unknown);

    let without = flow_with(|value| remove(&mut value["flows"][0]["edges"][0], "inputs")).unwrap();
    assert_eq!(without.flows[0].edges[0].inputs, None);

    let empty = flow_with(|value| value["flows"][0]["edges"][0]["inputs"] = json!([])).unwrap();
    assert_eq!(empty.flows[0].edges[0].inputs, Some(Vec::new()));
}

#[test]
fn unsupported_and_missing_versions_are_reported() {
    let unsupported = flow_with(|value| value["schema_version"] = json!(1)).unwrap_err();
    assert_eq!(
        unsupported.to_string(),
        "unsupported flow document version 1 (supported: 2)"
    );

    let future = r#"{"new_shape": true, "schema_version": 3}"#;
    let future = decode::<FlowDocument>(future).unwrap_err();
    assert!(future.to_string().contains("version 3"));

    let missing = flow_with(|value| remove(value, "schema_version")).unwrap_err();
    assert!(matches!(missing, DecodeError::MissingVersion { .. }));
}

#[test]
fn missing_required_fields_are_rejected() {
    assert_rejected(&[
        ("generation context", |v| remove(v, "generation_context")),
        ("flags", |v| remove(v, "flags")),
        ("flows", |v| remove(v, "flows")),
        ("edge confidence", |v| {
            remove(&mut v["flows"][0]["edges"][0], "confidence")
        }),
        ("edge endpoint", |v| {
            remove(&mut v["flows"][0]["edges"][0], "to")
        }),
        ("flag origin", |v| remove(&mut v["flags"][0], "origin")),
        ("flag reason", |v| remove(&mut v["flags"][0], "reason")),
        ("source symbol", |v| {
            remove(&mut v["flows"][0]["nodes"][0]["source"], "symbol")
        }),
    ]);
}

#[test]
fn unknown_values_and_fields_are_rejected() {
    assert_rejected(&[
        ("flag level", |v| v["flags"][0]["level"] = json!("urgent")),
        ("flag origin", |v| {
            v["flags"][0]["origin"] = json!("developer")
        }),
        ("edge kind", |v| {
            v["flows"][0]["edges"][0]["kind"] = json!("event")
        }),
        ("confidence", |v| {
            v["flows"][0]["edges"][0]["confidence"] = json!("certain")
        }),
        ("tool facts", |v| v["facts"] = json!({})),
        ("agent-claimed baseline", |v| {
            v["resolved_baseline"] = json!("abc")
        }),
        ("agent-claimed revision", |v| v["revision_id"] = json!("r1")),
        ("flow field", |v| v["flows"][0]["current"] = json!(true)),
        ("node field", |v| {
            v["flows"][0]["nodes"][0]["changed"] = json!(true)
        }),
        ("edge field", |v| {
            v["flows"][0]["edges"][0]["verified"] = json!(true)
        }),
        ("evidence field", |v| {
            v["flags"][0]["source"]["column"] = json!(1)
        }),
    ]);
}

#[test]
fn values_that_contradict_themselves_are_rejected() {
    assert_rejected(&[
        ("evidenced without evidence", |v| {
            v["flows"][0]["edges"][0]["confidence"] = json!("evidenced")
        }),
        ("blank reason", |v| v["flags"][0]["reason"] = json!("  ")),
        ("empty node ID", |v| {
            v["flows"][0]["nodes"][0]["id"] = json!("")
        }),
        ("flag without target", |v| {
            remove(&mut v["flags"][1], "path")
        }),
        ("flow without node", |v| {
            v["flags"][1]["flow"] = json!("ski-report")
        }),
        ("external with source", |v| {
            v["flows"][0]["nodes"][0]["external"] = json!(true)
        }),
        ("half a range", |v| {
            remove(&mut v["flows"][0]["nodes"][0]["source"], "line_end")
        }),
        ("reversed range", |v| {
            v["flows"][0]["nodes"][0]["source"]["line_end"] = json!(1)
        }),
        ("escaping path", |v| {
            v["flags"][1]["path"] = json!("../outside")
        }),
        ("windows path", |v| {
            v["flows"][0]["nodes"][0]["source"]["path"] = json!("C:\\x.rs")
        }),
    ]);
}

#[test]
fn null_means_absent_for_optional_and_defaulted_fields() {
    let document = flow_with(|value| {
        value["flows"][0]["systems"] = Value::Null;
        value["flows"][0]["nodes"][3]["external"] = Value::Null;
        value["flows"][0]["nodes"][3]["source"] = Value::Null;
        value["flows"][0]["edges"][0]["evidence"] = Value::Null;
    })
    .expect("null is read as absent");

    let flow = &document.flows[0];
    assert!(flow.systems.is_empty());
    assert_eq!(flow.nodes[3].location, NodeLocation::Unavailable);
    assert!(flow.edges[0].support.evidence().is_empty());
}

#[test]
fn a_missing_type_is_written_unknown_not_blank() {
    assert_rejected(&[
        ("blank input type", |v| {
            v["flows"][0]["edges"][0]["inputs"][0]["type"] = json!("")
        }),
        ("blank output type", |v| {
            v["flows"][0]["edges"][0]["output"]["type"] = json!("  ")
        }),
    ]);
}
