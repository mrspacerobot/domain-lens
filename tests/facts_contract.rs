use domain_lens::model::facts::{
    CallSite, Coverage, Declaration, FactDocument, ImplBlocks, ResolvedCall, SymbolId, SymbolParts,
    TypeFact,
};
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
        facts.files[1].coverage(),
        Coverage::Unsupported { .. }
    ));
    assert_eq!(facts.files[1].language(), None);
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
    let mut parts = SymbolParts::from(before);
    parts.signature = after.signature().map(str::to_owned);
    assert_eq!(SymbolId::new(parts).unwrap(), after);
}

#[test]
fn signatures_belong_to_java_methods_and_constructors_only() {
    assert!(declaration_of(java_method(json!("()"))).is_ok());

    let mut rust = java_method(json!("()"));
    rust["language"] = json!("rust");
    let mut class = java_method(json!("()"));
    class["kind"] = json!("class");
    let wrong = [
        java_method(Value::Null),
        java_method(json!("int")),
        rust,
        class,
    ];
    for symbol in wrong {
        let error = serde_json::from_value::<SymbolId>(symbol.clone()).unwrap_err();
        assert!(error.to_string().contains("symbol signature"), "{symbol}");
    }
}

#[test]
fn referenced_symbols_obey_the_signature_rule() {
    let unsigned = java_method(Value::Null);
    let call = |caller: &Value, candidates: Value, resolved: Value| {
        json!({"range": {"path": "a.rs", "line_start": 1, "line_end": 1}, "caller": caller,
            "callee": "f", "candidates": candidates, "resolved": resolved})
    };
    let resolved = json!({"target": unsigned, "resolved_by": "compiler"});
    for site in [
        call(&unsigned, json!([]), Value::Null),
        call(&Value::Null, json!([unsigned]), Value::Null),
        call(&Value::Null, json!([]), resolved),
    ] {
        assert!(serde_json::from_value::<CallSite>(site).is_err());
    }
}

#[test]
fn a_symbol_path_must_match_its_range() {
    let mut symbol = java_method(json!("()"));
    symbol["path"] = json!("Other.java");

    let error = declaration_of(symbol).unwrap_err();

    assert!(
        error
            .to_string()
            .contains("differs from the declaration range")
    );
}

#[test]
fn blank_explanations_and_types_are_rejected() {
    for status in ["declared", "language_implicit"] {
        let blank = json!({"status": status, "text": " "});
        assert!(
            serde_json::from_value::<TypeFact>(blank).is_err(),
            "{status}"
        );
    }
    let unknown = json!({"status": "unknown", "reason": ""});
    assert!(serde_json::from_value::<TypeFact>(unknown).is_err());
    for status in ["partial", "unsupported", "failed", "skipped"] {
        let blank = json!({"status": status, "reason": "  "});
        assert!(
            serde_json::from_value::<Coverage>(blank).is_err(),
            "{status}"
        );
    }
    let target = java_method(json!("()"));
    let resolved = json!({"target": target, "resolved_by": ""});
    assert!(serde_json::from_value::<ResolvedCall>(resolved).is_err());
}

fn range_in(path: &str) -> Value {
    json!({"path": path, "line_start": 1, "line_end": 1})
}

fn assert_file_rejected(expected: &str, change: impl FnOnce(&mut Value)) {
    let error = facts_with(|value| change(&mut value["files"][0])).unwrap_err();
    assert!(error.to_string().contains(expected), "{expected}: {error}");
}

#[test]
fn facts_must_come_from_their_own_file() {
    const OTHER: &str = "points at another path";
    assert_file_rejected(OTHER, |f| {
        f["path"] = json!({"kind": "portable", "path": "src/other.rs"})
    });
    assert_file_rejected(OTHER, |f| f["imports"][0]["range"] = range_in("b.rs"));
    assert_file_rejected(OTHER, |f| f["call_sites"][0]["range"] = range_in("b.rs"));
    assert_file_rejected(OTHER, |f| {
        f["call_sites"][0]["caller"]["path"] = json!("b.rs")
    });
    assert_file_rejected(OTHER, |f| {
        f["language"] = json!("java");
        f["declarations"] = json!([]);
        f["call_sites"] = json!([]);
        f["package"] = json!({"name": "a", "range": range_in("b.rs")});
    });
}

#[test]
fn facts_must_be_in_their_files_language() {
    const FOREIGN: &str = "another language";
    assert_file_rejected(FOREIGN, |f| f["language"] = json!("java"));
    assert_file_rejected(FOREIGN, |f| {
        f["package"] = json!({"name": "a", "range": range_in("src/gauge.rs")})
    });
}

#[test]
fn coverage_limits_what_a_file_may_carry() {
    for status in ["analyzed", "partial"] {
        assert_file_rejected("need a language", |f| {
            f["coverage"] = json!({"status": status});
            if status == "partial" {
                f["coverage"]["reason"] = json!("r");
            }
            f["language"] = Value::Null;
        });
    }
    for status in ["unsupported", "failed", "skipped"] {
        assert_file_rejected("carry no facts", |f| {
            f["coverage"] = json!({"status": status, "reason": "r"})
        });
    }
}

#[test]
fn implementation_blocks_are_ordered_and_start_the_range() {
    let block = |line| {
        json!({"range": {"path": "a.rs", "line_start": line, "line_end": line},
        "type_parameters": []})
    };
    let implementation = |blocks: Value| {
        let symbol = json!({"language": "rust", "path": "a.rs", "scope": [],
            "kind": "implementation", "name": "A", "signature": null});
        let detail = json!({"kind": "implementation", "blocks": blocks, "trait_name": null});
        let range = json!({"path": "a.rs", "line_start": 1, "line_end": 1});
        serde_json::from_value::<Declaration>(
            json!({"symbol": symbol, "range": range, "detail": detail}),
        )
    };

    assert!(implementation(json!([block(1), block(3)])).is_ok());
    assert!(implementation(json!([])).is_err());
    assert!(implementation(json!([block(3), block(1)])).is_err());
    assert!(implementation(json!([block(2), block(3)])).is_err());
}

#[test]
fn implementation_blocks_can_share_a_line_but_not_overlap() {
    let blocks = |ranges: &[(u32, u32)]| {
        let blocks: Vec<Value> = ranges
            .iter()
            .map(|(start, end)| {
                json!({"range": {"path": "a.rs", "line_start": start, "line_end": end},
                "type_parameters": []})
            })
            .collect();
        serde_json::from_value::<ImplBlocks>(json!(blocks))
    };

    // `impl A { fn a() {} } impl A { fn b() {} }`
    assert!(blocks(&[(1, 1), (1, 1)]).is_ok());
    // The second block starts on the line that closes the first.
    assert!(blocks(&[(1, 3), (3, 5)]).is_ok());
    assert!(blocks(&[(1, 3), (2, 5)]).is_err());
    assert!(blocks(&[(1, 5), (1, 1)]).is_err());
}
