use domain_lens::model::review::{
    BranchState, ContentKind, FileState, IndexState, InventoryPath, ReviewContext, Stage,
    UnrepresentableReason,
};
use domain_lens::model::{DecodeError, decode};
use domain_lens::review::Selection;
use domain_lens::source::RepoPath;
use serde_json::{Value, json};

const CONTEXT: &str = include_str!("../docs/contracts/examples/review-context.json");
const SELECTION: &str = include_str!("../docs/contracts/examples/selection.json");
const FILE_STATES: &str = include_str!("../docs/contracts/examples/file-states.json");

fn context_with(change: impl FnOnce(&mut Value)) -> Result<ReviewContext, DecodeError> {
    let mut value: Value = serde_json::from_str(CONTEXT).expect("example is JSON");
    change(&mut value);
    decode(&value.to_string())
}

fn file_states() -> Vec<FileState> {
    serde_json::from_str(FILE_STATES).expect("example file states decode")
}

#[test]
fn review_context_round_trips() {
    let context: ReviewContext = decode(CONTEXT).expect("example decodes");
    let encoded = serde_json::to_string(&context).expect("context encodes");

    assert_eq!(decode::<ReviewContext>(&encoded).unwrap(), context);
}

#[test]
fn stored_selection_round_trips() {
    let selection: Selection = decode(SELECTION).expect("example decodes");
    let encoded = serde_json::to_string(&selection).expect("selection encodes");

    assert_eq!(decode::<Selection>(&encoded).unwrap(), selection);
    assert!(decode::<Selection>(&SELECTION.replace("\"main\"", "\" \"")).is_err());
}

#[test]
fn detached_worktree_is_a_tagged_state() {
    let context = context_with(|value| value["worktree"]["branch"] = json!({"kind": "detached"}))
        .expect("detached context decodes");

    assert_eq!(context.worktree.branch, BranchState::Detached {});
}

#[test]
fn unsupported_version_is_named() {
    let error = context_with(|value| value["schema_version"] = json!(9)).unwrap_err();

    assert_eq!(
        error.to_string(),
        "unsupported review context version 9 (supported: 1)"
    );
}

#[test]
fn version_is_checked_even_without_the_decode_helper() {
    let json = CONTEXT.replace("\"schema_version\": 1", "\"schema_version\": 9");
    let error = serde_json::from_str::<ReviewContext>(&json).unwrap_err();

    assert!(error.to_string().contains("version 9"));
}

#[test]
fn missing_version_is_reported() {
    let error = context_with(|value| {
        value.as_object_mut().unwrap().remove("schema_version");
    })
    .unwrap_err();

    assert!(matches!(error, DecodeError::MissingVersion { .. }));
}

type Change = fn(&mut Value);

#[test]
fn malformed_review_contexts_are_rejected() {
    let cases: [(&str, Change); 8] = [
        ("missing baseline", |value| {
            value.as_object_mut().unwrap().remove("resolved_baseline");
        }),
        ("blank context ID", |value| value["context_id"] = json!(" ")),
        ("abbreviated commit", |value| {
            value["resolved_baseline"] = json!("0123abc")
        }),
        ("unknown branch kind", |value| {
            value["worktree"]["branch"] = json!({"kind": "floating"})
        }),
        ("named without name", |value| {
            value["worktree"]["branch"] = json!({"kind": "named"})
        }),
        ("detached with name", |value| {
            value["worktree"]["branch"] = json!({"kind": "detached", "name": "main"})
        }),
        ("unknown field", |value| value["head"] = json!("x")),
        ("unknown nested field", |value| {
            value["worktree"]["agent"] = json!("x")
        }),
    ];
    for (label, change) in cases {
        assert!(context_with(change).is_err(), "should reject: {label}");
    }
}

#[test]
fn file_states_round_trip() {
    let states = file_states();
    let encoded = serde_json::to_string(&states).expect("states encode");

    assert_eq!(
        serde_json::from_str::<Vec<FileState>>(&encoded).unwrap(),
        states
    );
}

#[test]
fn staged_unstaged_and_canceled_out_content_stay_distinct() {
    let states = file_states();
    let ids = |state: &FileState| {
        let index = match state.index() {
            IndexState::Present { file } => Some(file.content_id.clone()),
            _ => None,
        };
        let id = |stage: &Stage| stage.file().map(|file| file.content_id.clone());
        (id(state.base()), index, id(state.worktree()))
    };

    let (base, index, worktree) = ids(&states[0]);
    assert!(base != index && index != worktree);

    let (base, index, worktree) = ids(&states[1]);
    assert!(base == worktree && index != base);
}

#[test]
fn deletion_rename_conflict_and_untracked_are_representable() {
    let states = file_states();
    let path = |text: &str| InventoryPath::Portable {
        path: RepoPath::new(text).unwrap(),
    };

    assert!(states[2].worktree().file().is_none());
    assert_eq!(states[2].path(), Some(&path("src/c.rs")));
    assert_eq!(states[3].base().file().unwrap().path, path("src/old.rs"));
    assert_eq!(states[3].path(), Some(&path("src/new.rs")));
    assert!(matches!(states[4].index(), IndexState::Conflicted(_)));
    assert!(states[5].is_untracked());
    assert_eq!(
        states[5].worktree().file().unwrap().content,
        ContentKind::Binary
    );
    assert!(!states[0].is_untracked());
}

/// A submodule, and a file too large to look at, are not claimed to be text or
/// binary.
#[test]
fn content_that_was_not_examined_is_representable() {
    let states = file_states();
    let submodule = states.last().unwrap().worktree().file().unwrap();

    assert_eq!(submodule.content, ContentKind::NotExamined);
}

#[test]
fn unrepresentable_path_stays_listed_but_not_linkable() {
    let states = file_states();
    let listed = states[7].path().expect("the entry keeps its path");

    assert!(matches!(listed, InventoryPath::Unrepresentable(_)));
    assert_eq!(listed.portable(), None);
}

#[test]
fn windows_style_paths_are_rejected_on_every_host() {
    for path in [
        r"C:\src\a.rs",
        "C:/src/a.rs",
        r"\\server\share",
        "//server/share",
    ] {
        assert!(RepoPath::new(path).is_err(), "should reject: {path}");
    }
}

#[test]
fn invalid_file_states_are_rejected() {
    let absent = json!({"state": "absent"});
    let nowhere = json!({"base": absent, "head": absent, "index": absent, "worktree": absent});
    let error = serde_json::from_value::<FileState>(nowhere).unwrap_err();
    assert!(error.to_string().contains("absent in every representation"));

    let path = json!({"kind": "portable", "path": "../outside"});
    assert!(serde_json::from_value::<InventoryPath>(path).is_err());
    let extra = json!({"state": "absent", "file": null});
    assert!(serde_json::from_value::<Stage>(extra).is_err());
    let unknown = json!({"state": "ignored"});
    assert!(serde_json::from_value::<Stage>(unknown).is_err());
}

fn raw_path(raw_hex: &str, reason: &str) -> Result<InventoryPath, serde_json::Error> {
    serde_json::from_value(json!({"kind": "unrepresentable", "display": "x",
        "raw_hex": raw_hex, "reason": reason}))
}

#[test]
fn unrepresentable_reason_must_match_the_bytes() {
    // "a.rs" is portable, "a:b" is UTF-8 but not portable, 0xff is not UTF-8.
    for reason in ["not_utf8", "not_portable"] {
        assert!(raw_path("612e7273", reason).is_err(), "portable: {reason}");
    }
    assert!(raw_path("613a62", "not_portable").is_ok());
    assert!(raw_path("613a62", "not_utf8").is_err());
    assert!(raw_path("61ff", "not_utf8").is_ok());
    assert!(raw_path("61ff", "not_portable").is_err());
}

#[test]
fn path_bytes_pick_their_own_case() {
    let portable = InventoryPath::from_bytes(b"src/a.rs").unwrap();
    assert_eq!(portable.portable().unwrap().as_str(), "src/a.rs");

    for (bytes, expected) in [
        (&b"a:b"[..], UnrepresentableReason::NotPortable),
        (&b"a\\b"[..], UnrepresentableReason::NotPortable),
        (&b"a/../b"[..], UnrepresentableReason::NotPortable),
        (&[b'a', 0xff][..], UnrepresentableReason::NotUtf8),
    ] {
        let InventoryPath::Unrepresentable(path) = InventoryPath::from_bytes(bytes).unwrap() else {
            panic!("linkable: {bytes:?}");
        };
        assert_eq!(path.reason(), expected, "{bytes:?}");
        assert_eq!(path.raw_hex().to_bytes(), bytes);
        let encoded = serde_json::to_value(InventoryPath::Unrepresentable(path.clone())).unwrap();
        let decoded: InventoryPath = serde_json::from_value(encoded).unwrap();
        assert_eq!(decoded, InventoryPath::Unrepresentable(path));
    }
    assert!(InventoryPath::from_bytes(b"").is_err());
}

#[test]
fn a_conflict_needs_at_least_one_side() {
    let absent = json!({"state": "absent"});
    let conflict = json!({"state": "conflicted", "ancestor": absent, "ours": absent,
        "theirs": absent});

    let error = serde_json::from_value::<IndexState>(conflict).unwrap_err();

    assert!(error.to_string().contains("at least one side"));
}

#[test]
fn an_unreadable_file_exists_without_a_content_id() {
    let states = file_states();
    let locked = &states[8];

    assert_eq!(
        locked.path().unwrap().portable().unwrap().as_str(),
        "secrets/locked.txt"
    );
    assert!(locked.is_untracked());
    assert_eq!(locked.worktree().file(), None);

    let path = json!({"kind": "portable", "path": "a"});
    let blank = json!({"state": "unreadable", "path": path, "reason": " "});
    assert!(serde_json::from_value::<Stage>(blank).is_err());
    let identified = json!({"state": "unreadable", "path": path, "reason": "denied",
        "content_id": "c"});
    assert!(serde_json::from_value::<Stage>(identified).is_err());

    let listed = json!({"state": "unreadable", "path": path, "reason": "corrupt object"});
    let absent = json!({"state": "absent"});
    let only_index = json!({"base": absent, "head": absent, "index": listed, "worktree": absent});
    let only_index: FileState = serde_json::from_value(only_index).unwrap();
    assert!(only_index.path().is_some());
}
