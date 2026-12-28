//! Checks the hand-written expectations against the fixture sources. No
//! analyzer produces or verifies these facts.

use std::collections::BTreeSet;
use std::path::Path;

use domain_lens::model::facts::{
    Coverage, Declaration, DeclarationDetail, FactDocument, FileFacts, SymbolId, SymbolKind,
    TypeFact,
};
use domain_lens::model::flow::{FlowDocument, NodeLocation};
use domain_lens::model::review::{FileState, InventoryPath, SnapshotRef};
use domain_lens::model::{NonBlankText, decode};
use domain_lens::source::{RepoPath, SourceCodeRange};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    #[serde(rename = "description")]
    _description: String,
    snapshot: SnapshotRef,
    fact_documents: Vec<String>,
    inventory: Vec<FileState>,
    unchanged_context: Vec<RepoPath>,
    other_coverage: Vec<OtherCoverage>,
    unmapped_changed_paths: Vec<RepoPath>,
    flow: FlowDocument,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OtherCoverage {
    path: InventoryPath,
    coverage: Coverage,
}

fn read(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn scenario() -> Scenario {
    serde_json::from_str(&read("fixtures/contracts/scenario.json")).expect("scenario decodes")
}

fn fact_documents() -> Vec<FactDocument> {
    let decode_document =
        |name: &String| decode(&read(&format!("fixtures/contracts/{name}"))).expect("facts decode");
    scenario()
        .fact_documents
        .iter()
        .map(decode_document)
        .collect()
}

fn files() -> Vec<FileFacts> {
    fact_documents().into_iter().flat_map(|d| d.files).collect()
}

fn declarations() -> Vec<Declaration> {
    files()
        .into_iter()
        .flat_map(|f| f.declarations().to_vec())
        .collect()
}

/// The lines a range covers, failing if it reaches past the file.
fn lines_of(range: &SourceCodeRange) -> String {
    let source = read(range.repo_path().as_str());
    let lines: Vec<&str> = source.lines().collect();
    assert!(range.line_end() <= lines.len(), "out of file: {range:?}");
    lines[range.line_start() - 1..range.line_end()].join("\n")
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
}

#[test]
fn each_declaration_lies_in_its_file_and_names_itself() {
    for declaration in declarations() {
        let text = lines_of(declaration.range());
        let name = declaration.symbol().name().as_str();
        // A trait implementation is named `<Type as Trait>`.
        for part in words(name).filter(|word| *word != "as") {
            assert!(words(&text).any(|w| w == part), "{name} not in {text}");
        }
    }
}

#[test]
fn facts_belong_to_their_file_and_snapshot() {
    for document in fact_documents() {
        assert_eq!(document.snapshot, scenario().snapshot);
    }
    for file in files() {
        let path = file.path().portable().expect("fixture paths are portable");
        let declared = file.declarations().iter().map(|d| (d.symbol(), d.range()));
        for (symbol, range) in declared {
            assert_eq!((symbol.path(), &range.repo_path()), (path, path));
        }
    }
}

#[test]
fn call_sites_imports_and_packages_point_at_their_text() {
    for file in files() {
        for call in file.call_sites() {
            let name = words(&call.callee).last().expect("a callee name");
            assert!(lines_of(&call.range).contains(name), "{}", call.callee);
        }
        for import in file.imports() {
            assert!(lines_of(&import.range).contains(&import.path));
        }
        if let Some(package) = file.package() {
            assert!(lines_of(&package.range).contains(&package.name));
        }
    }
}

#[test]
fn symbols_are_unique_and_every_reference_is_declared() {
    let symbols: Vec<SymbolId> = declarations().iter().map(|d| d.symbol().clone()).collect();
    let unique: std::collections::HashSet<_> = symbols.iter().collect();
    assert_eq!(unique.len(), symbols.len());

    for call in files().into_iter().flat_map(|f| f.call_sites().to_vec()) {
        for symbol in call.caller.iter().chain(&call.candidates) {
            assert!(unique.contains(symbol), "undeclared: {symbol:?}");
        }
        assert_eq!(call.resolved, None);
    }
}

fn named(name: &str, kind: SymbolKind) -> Vec<Declaration> {
    let matches = |d: &Declaration| d.symbol().name().as_str() == name && d.symbol().kind() == kind;
    declarations().into_iter().filter(matches).collect()
}

#[test]
fn overloads_and_trait_methods_have_distinct_identities() {
    let java = named("fetch", SymbolKind::Method);
    let signatures: BTreeSet<_> = java
        .iter()
        .filter(|d| d.symbol().scope() == ["SnowGateway"])
        .map(|d| d.symbol().signature().map(str::to_owned))
        .collect();
    assert_eq!(signatures.len(), 2);

    let scopes: BTreeSet<_> = named("reading", SymbolKind::Method)
        .iter()
        .map(|d| d.symbol().scope().join("."))
        .collect();
    let expected = ["<SnowGauge as Measure>", "Measure", "SnowGauge"];
    assert_eq!(scopes, expected.map(String::from).into());
}

fn return_type(name: &str) -> TypeFact {
    let declaration = named(name, SymbolKind::Method).remove(0);
    let DeclarationDetail::Method { callable, .. } = declaration.detail() else {
        panic!("{name} is not a method");
    };
    callable.return_type.clone()
}

#[test]
fn implicit_unit_and_declared_void_are_not_unknown() {
    let implicit = TypeFact::LanguageImplicit {
        text: NonBlankText::new("()").unwrap(),
    };
    let void = TypeFact::Declared {
        text: NonBlankText::new("void").unwrap(),
    };

    assert_eq!(return_type("reset"), implicit);
    assert_eq!(return_type("close"), void);
}

#[test]
fn java_supertypes_and_enum_fields_are_carried() {
    let class = named("SnowGateway", SymbolKind::Class).remove(0);
    let DeclarationDetail::Class { supertypes, .. } = class.detail() else {
        panic!("not a class");
    };
    assert_eq!(supertypes.extends, ["Cache"]);
    assert_eq!(supertypes.implements, ["Source"]);

    let depth = named("Depth", SymbolKind::Enum).remove(0);
    let DeclarationDetail::Enum {
        variants, fields, ..
    } = depth.detail()
    else {
        panic!("not an enum");
    };
    assert_eq!((variants.len(), fields[0].name.as_str()), (2, "cm"));
}

fn changed_paths() -> BTreeSet<RepoPath> {
    scenario()
        .inventory
        .iter()
        .filter_map(|state| state.path()?.portable().cloned())
        .collect()
}

fn mapped_paths() -> BTreeSet<RepoPath> {
    let nodes = scenario().flow.flows.into_iter().flat_map(|f| f.nodes);
    let path = |location| match location {
        NodeLocation::Local { range, .. } => {
            lines_of(&range);
            Some(range.repo_path())
        }
        _ => None,
    };
    nodes.filter_map(|node| path(node.location)).collect()
}

#[test]
fn scenario_mixes_context_unsupported_and_unmapped_paths() {
    let scenario = scenario();
    let (changed, mapped) = (changed_paths(), mapped_paths());
    let unmapped: Vec<_> = changed.difference(&mapped).cloned().collect();
    assert_eq!(unmapped, scenario.unmapped_changed_paths);

    for neighbour in &scenario.unchanged_context {
        assert!(mapped.contains(neighbour) && !changed.contains(neighbour));
    }
    for entry in &scenario.other_coverage {
        assert!(changed.contains(entry.path.portable().unwrap()));
        assert!(matches!(entry.coverage, Coverage::Unsupported { .. }));
    }
}

#[test]
fn every_changed_path_has_a_coverage_statement() {
    let other = scenario().other_coverage.into_iter().map(|e| e.path);
    let covered: BTreeSet<_> = files()
        .into_iter()
        .map(|f| f.path().clone())
        .chain(other)
        .filter_map(|path| path.portable().cloned())
        .collect();

    assert!(changed_paths().is_subset(&covered));
}

#[test]
fn a_later_inherent_block_keeps_its_own_bounds() {
    let inherent = named("SnowGauge", SymbolKind::Implementation).remove(0);
    let DeclarationDetail::Implementation { blocks, .. } = inherent.detail() else {
        panic!("not an implementation");
    };
    let bounds: Vec<_> = blocks.iter().map(|b| b.type_parameters.clone()).collect();
    assert_eq!(bounds, [vec![], vec!["SnowGauge: Display".to_owned()]]);
    for block in blocks.iter() {
        assert!(lines_of(&block.range).starts_with("impl SnowGauge"));
    }
}
