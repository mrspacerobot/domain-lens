//! The hand-written surface and our catalog against the published 1.0 schemas,
//! copied under `spec/`. Nothing here needs the network.

mod common;

use common::{column, spec_example, surface, with_components};
use jsonschema::{Registry, Validator};
use serde_json::{Value, json};

const ENVELOPE: &str = include_str!("../spec/v1_0/agent_to_renderer.json");
const COMMON_TYPES: &str = include_str!("../spec/v1_0/common_types.json");
const DEFINITION: &str = include_str!("../spec/v1_0/catalog_definition.json");
const CATALOG: &str = include_str!("../catalog/review.json");
const BASE: &str = "https://a2ui.org/specification/v1_0/";

fn parse(text: &str) -> Value {
    serde_json::from_str(text).expect("valid JSON")
}

fn errors(schema: &Value, catalog: &Value, instance: &Value) -> Vec<String> {
    let common = parse(COMMON_TYPES);
    let registry = Registry::new()
        .add(format!("{BASE}common_types.json"), &common)
        .expect("common types register")
        .add(format!("{BASE}catalog.json"), catalog)
        .expect("catalog registers")
        .prepare()
        .expect("registry prepares");
    let validator: Validator = jsonschema::options()
        .with_registry(&registry)
        .build(schema)
        .expect("schema compiles");
    let errors = validator.iter_errors(instance);
    errors
        .map(|e| format!("{}: {e}", e.instance_path()))
        .collect()
}

/// The catalog under the placeholder name the wire schemas use, as the
/// upstream test runner does.
fn aliased(mut catalog: Value) -> Value {
    catalog["$id"] = json!(format!("{BASE}catalog.json"));
    catalog
}

/// The published envelope alone. It does not know any component.
fn envelope_errors(message: &Value) -> Vec<String> {
    errors(&parse(ENVELOPE), &aliased(parse(CATALOG)), message)
}

fn composed() -> Value {
    let mut schema = parse(ENVELOPE);
    let component = schema["$defs"]["Component"].clone();
    schema["$defs"]["Component"] = json!({
        "allOf": [component, { "$ref": "catalog.json#/$defs/anyComponent" }],
        "unevaluatedProperties": false,
    });
    schema
}

/// The IDs of the components the catalog does not accept, one by one, because
/// the envelope's `oneOf` hides which part of a message failed.
fn rejected_components(catalog: Value, message: &Value) -> Vec<String> {
    let mut schema = composed();
    schema.as_object_mut().expect("object").remove("oneOf");
    schema["$id"] = json!(format!("{BASE}agent_to_renderer.json"));
    schema["$ref"] = json!("#/$defs/Component");
    let catalog = aliased(catalog);
    let list = message["createSurface"]["components"].as_array();
    let failing = list.expect("components").iter();
    let failing = failing.filter(|one| !errors(&schema, &catalog, one).is_empty());
    failing
        .map(|one| one["id"].as_str().unwrap_or("?").to_owned())
        .collect()
}

/// The envelope with each component held to the catalog, composed the way
/// `specification/v1_0/test/run_tests.py` composes it.
fn full_errors_with(catalog: Value, message: &Value) -> Vec<String> {
    errors(&composed(), &aliased(catalog), message)
}

fn full_errors(message: &Value) -> Vec<String> {
    full_errors_with(parse(CATALOG), message)
}

#[test]
fn the_hand_written_surface_validates() {
    assert_eq!(full_errors(&surface()), Vec::<String>::new());
}

#[test]
fn the_catalog_validates_against_the_catalog_definition() {
    let catalog = parse(CATALOG);
    let found = errors(&parse(DEFINITION), &aliased(catalog.clone()), &catalog);
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn the_spec_example_envelope_conforms() {
    assert_eq!(envelope_errors(&spec_example()), Vec::<String>::new());
}

#[test]
fn the_spec_example_needs_only_a_system_map_in_the_catalog() {
    let example = spec_example();
    assert!(!full_errors(&example).is_empty());
    assert_eq!(rejected_components(parse(CATALOG), &example), ["map"]);

    let mut catalog = parse(CATALOG);
    catalog["components"]["SystemMap"] = json!({
        "type": "object",
        "properties": {
            "component": { "const": "SystemMap" },
            "flows": { "$ref": "common_types.json#/$defs/DataBinding" },
        },
        "required": ["component", "flows"],
    });
    let one_of = catalog["$defs"]["anyComponent"]["oneOf"].as_array_mut();
    one_of
        .expect("a list")
        .push(json!({ "$ref": "#/components/SystemMap" }));
    assert_eq!(full_errors_with(catalog, &example), Vec::<String>::new());
}

#[test]
fn the_schemas_reject_old_spellings() {
    let mut old_version = surface();
    old_version["version"] = json!("0.9");
    let mut old_binding = surface();
    old_binding["createSurface"]["components"][2]["flags"] = json!({ "path": "/flags" });
    assert!(!full_errors(&old_version).is_empty());
    assert!(!full_errors(&old_binding).is_empty());
}

/// Why the schemas are not enough on their own.
#[test]
fn the_schemas_accept_what_only_code_catches() {
    let text = json!({ "id": "root", "component": "Text", "text": "a" });
    let mut facts = surface();
    facts["createSurface"]["dataModel"]["facts"] = json!({});
    let mut other_list = surface();
    other_list["createSurface"]["components"][2]["flags"] = json!({ "@path": "/nothing" });
    let accepted = [
        with_components(json!([column("root", &["root"])])),
        with_components(json!([column("root", &["gone"])])),
        with_components(json!([text.clone(), text])),
        facts,
        other_list,
    ];
    for message in accepted {
        assert_eq!(full_errors(&message), Vec::<String>::new(), "{message}");
    }
}
