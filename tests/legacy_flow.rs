use domain_lens::flow::compat::adapt_v1;
use domain_lens::model::flow::{Confidence, EdgeKind, NodeLocation};
use domain_lens::model::revision::Freshness;
use serde_json::{Value, json};

const EXAMPLE: &str = include_str!("../example-flow.json");

fn original() -> Value {
    serde_json::from_str(EXAMPLE).expect("the example is JSON")
}

#[test]
fn every_node_is_preserved_without_invented_source() {
    let flow = adapt_v1(EXAMPLE).expect("the example adapts").flow;
    let original = original();
    let expected = original["nodes"].as_array().unwrap();

    assert_eq!(flow.nodes.len(), 5);
    for (node, expected) in flow.nodes.iter().zip(expected) {
        assert_eq!(node.id.as_str(), expected["id"]);
        assert_eq!(node.label, expected["label"]);
        match &node.location {
            NodeLocation::SymbolOnly { path, symbol } => {
                assert_eq!(path.as_str(), expected["source"]["path"]);
                assert_eq!(*symbol, expected["source"]["symbol"]);
            }
            NodeLocation::Unavailable => assert_eq!(expected["source"], Value::Null),
            other => panic!("invented location: {other:?}"),
        }
    }
}

#[test]
fn every_edge_keeps_direction_and_text_and_claims_nothing_else() {
    let flow = adapt_v1(EXAMPLE).expect("the example adapts").flow;
    let original = original();
    let expected = original["edges"].as_array().unwrap();

    assert_eq!(flow.edges.len(), 8);
    for (edge, expected) in flow.edges.iter().zip(expected) {
        assert_eq!(edge.from.as_str(), expected["from"]);
        assert_eq!(edge.to.as_str(), expected["to"]);
        assert_eq!(edge.data.as_deref(), expected["data"].as_str());
        let kind = serde_json::to_value(edge.kind).unwrap();
        assert_eq!(kind, expected["kind"]);
        assert_eq!(edge.support.confidence(), Confidence::Unknown);
        assert!(edge.support.evidence().is_empty());
        assert_eq!(edge.inputs, None);
        assert_eq!(edge.output, None);
        assert_eq!(edge.interface, None);
    }
    assert_eq!(flow.edges[0].kind, EdgeKind::Request);
}

#[test]
fn freshness_is_unknown_and_no_system_is_invented() {
    let legacy = adapt_v1(EXAMPLE).expect("the example adapts");

    assert_eq!(legacy.freshness, Freshness::Unknown);
    assert!(legacy.flow.systems.is_empty());
    assert_eq!(legacy.flow.label, original()["description"]);
}

#[test]
fn only_version_one_is_adapted() {
    let mut newer = original();
    newer["schema_version"] = json!(2);

    let error = adapt_v1(&newer.to_string()).unwrap_err();

    assert!(error.to_string().contains("legacy flow version 2"));
}

#[test]
fn malformed_legacy_documents_are_rejected() {
    let mut missing = original();
    missing["edges"][0].as_object_mut().unwrap().remove("data");
    assert!(adapt_v1(&missing.to_string()).is_err());

    let mut extra = original();
    extra["nodes"][0]["confidence"] = json!("evidenced");
    assert!(adapt_v1(&extra.to_string()).is_err());
}
