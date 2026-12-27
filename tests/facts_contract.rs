use domain_lens::model::facts::{Coverage, Declaration, FactDocument, SymbolId, TypeFact};
use domain_lens::model::{DecodeError, decode};
use serde_json::{Value, json};

const FACTS: &str = include_str!("../docs/contracts/examples/facts.json");

type Change = fn(&mut Value);

fn facts_with(change: impl FnOnce(&mut Value)) -> Result<FactDocument, DecodeError> {
    let mut value: Value = serde_json::from_str(FACTS).expect("example is JSON");
    change(&mut value);
    decode(&value.to_string())
}

#[test]
fn fact_document_round_trips() {
    let facts: FactDocument = decode(FACTS).expect("example decodes");
    let encoded = serde_json::to_string(&facts).expect("facts encode");

    assert_eq!(decode::<FactDocument>(&encoded).unwrap(), facts);
}

#[test]
fn unsupported_files_stay_listed_with_a_reason() {
    let facts: FactDocument = decode(FACTS).expect("example decodes");

    assert!(matches!(
        facts.files[1].coverage,
        Coverage::Unsupported { .. }
    ));
    assert_eq!(facts.files[1].language, None);
}

#[test]
fn unsupported_version_is_named() {
    let error = facts_with(|value| value["schema_version"] = json!(2)).unwrap_err();

    assert!(error.to_string().contains("source fact document version 2"));
}

#[test]
fn malformed_fact_documents_are_rejected() {
    let cases: [(&str, Change); 5] = [
        ("missing snapshot", |value| {
            value.as_object_mut().unwrap().remove("snapshot");
        }),
        ("unknown side", |value| value["side"] = json!("index")),
        ("skipped without reason", |value| {
            value["files"][1]["coverage"] = json!({"status": "skipped"})
        }),
        ("unknown language", |value| {
            value["files"][0]["language"] = json!("python")
        }),
        ("unknown field", |value| {
            value["files"][0]["confidence"] = json!(1)
        }),
    ];
    for (label, change) in cases {
        assert!(facts_with(change).is_err(), "should reject: {label}");
    }
}

#[test]
fn symbol_kind_must_match_the_declaration() {
    let error = facts_with(|value| {
        value["files"][0]["declarations"][0]["symbol"]["kind"] = json!("method")
    })
    .unwrap_err();

    assert!(error.to_string().contains("symbol kind does not match"));
}

#[test]
fn unknown_type_needs_a_reason() {
    let unknown: TypeFact =
        serde_json::from_value(json!({"status": "unknown", "reason": "macro output"}))
            .expect("unknown with a reason decodes");

    assert!(matches!(unknown, TypeFact::Unknown { .. }));
    assert!(serde_json::from_value::<TypeFact>(json!({"status": "unknown"})).is_err());
}

#[test]
fn declaration_requires_a_range() {
    let symbol = json!({"language": "rust", "path": "a.rs", "scope": [], "kind": "trait",
        "name": "A", "signature": null});
    let detail = json!({"kind": "trait", "type_parameters": []});

    let result = serde_json::from_value::<Declaration>(json!({"symbol": symbol, "detail": detail}));

    assert!(result.is_err());
}

fn java_method(signature: Value) -> Value {
    json!({"language": "java", "path": "Gateway.java", "scope": ["Gateway"],
        "kind": "method", "name": "fetch", "signature": signature})
}

fn declaration_of(symbol: Value) -> Result<Declaration, serde_json::Error> {
    let range = json!({"path": "Gateway.java", "line_start": 1, "line_end": 1});
    let callable = json!({"type_parameters": [], "parameters": [],
        "return_type": {"status": "declared", "text": "void"}});
    let detail = json!({"kind": "method", "receiver": null, "callable": callable});
    serde_json::from_value(json!({"symbol": symbol, "range": range, "detail": detail}))
}

#[test]
fn a_changed_java_parameter_changes_only_the_signature() {
    let before: SymbolId = serde_json::from_value(java_method(json!("(int)"))).unwrap();
    let after: SymbolId = serde_json::from_value(java_method(json!("(long)"))).unwrap();

    assert_ne!(before, after);
    let signature = after.signature.clone();
    assert_eq!(
        SymbolId {
            signature,
            ..before
        },
        after
    );
}

#[test]
fn signatures_belong_to_java_methods_and_constructors_only() {
    assert!(declaration_of(java_method(json!("()"))).is_ok());

    let missing = declaration_of(java_method(Value::Null)).unwrap_err();
    assert!(missing.to_string().contains("symbol signature"));

    let mut rust = java_method(json!("()"));
    rust["language"] = json!("rust");
    assert!(declaration_of(rust).is_err());
}
