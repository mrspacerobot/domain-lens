use domain_lens::model::decode;
use domain_lens::model::flow::FlowDocument;
use domain_lens::model::revision::{AcceptedRevision, ExpectedRevision};
use serde_json::{Value, json};

const REVISION: &str = include_str!("../docs/contracts/examples/accepted-revision.json");

type Change = fn(&mut Value);

fn value() -> Value {
    serde_json::from_str(REVISION).expect("example is JSON")
}

#[test]
fn accepted_revision_round_trips() {
    let revision: AcceptedRevision = decode(REVISION).expect("example decodes");
    let encoded = serde_json::to_string(&revision).expect("revision encodes");

    assert_eq!(decode::<AcceptedRevision>(&encoded).unwrap(), revision);
}

#[test]
fn first_publication_is_explicit() {
    let mut first = value();
    first["expected"] = json!({"kind": "first_publication"});
    let revision: AcceptedRevision = decode(&first.to_string()).unwrap();

    assert_eq!(revision.expected, ExpectedRevision::FirstPublication {});
}

#[test]
fn malformed_revisions_are_rejected() {
    let cases: [(&str, Change); 7] = [
        ("no expectation", |v| {
            v.as_object_mut().unwrap().remove("expected");
        }),
        ("empty string as expectation", |v| v["expected"] = json!("")),
        ("blank expected ID", |v| {
            v["expected"] = json!({"kind": "existing", "revision_id": ""})
        }),
        ("first publication with an ID", |v| {
            v["expected"] = json!({"kind": "first_publication", "revision_id": "r"})
        }),
        ("future version", |v| v["schema_version"] = json!(2)),
        ("future flow inside", |v| {
            v["flow"]["schema_version"] = json!(3)
        }),
        ("claimed freshness", |v| v["freshness"] = json!("current")),
    ];
    for (label, change) in cases {
        let mut changed = value();
        change(&mut changed);
        let result = decode::<AcceptedRevision>(&changed.to_string());

        assert!(result.is_err(), "should reject: {label}");
    }
}

#[test]
fn an_agent_payload_cannot_supply_envelope_fields() {
    let envelope = value();
    for field in [
        "revision_id",
        "expected",
        "context",
        "snapshot",
        "inventory",
        "producer",
        "accepted_at_unix_seconds",
    ] {
        let mut payload = envelope["flow"].clone();
        payload[field] = envelope[field].clone();

        let result = decode::<FlowDocument>(&payload.to_string());

        assert!(result.is_err(), "should reject: {field}");
    }
}
