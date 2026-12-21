use domain_lens::source::SourceCodeRange;
use std::path::PathBuf;

#[test]
fn public_api_constructs_and_exposes_a_range() {
    let expected_path = PathBuf::from("src/main.rs");
    let source_code_range =
        SourceCodeRange::new(expected_path.clone(), 1, 3).expect("the test range should be valid");

    assert_eq!(source_code_range.path(), expected_path.as_path());
    assert_eq!(source_code_range.line_start(), 1);
    assert_eq!(source_code_range.line_end(), 3);
}

#[test]
fn invalid_passed_json_fails() {
    let json = r#"{"path":"example.rs","line_start":0,"line_end":1}"#;
    let result: Result<SourceCodeRange, serde_json::Error> = serde_json::from_str(json);
    let error = result.err().expect("zero start must fail");
    assert!(
        error
            .to_string()
            .contains("line start must be greater than zero")
    );
}

#[test]
fn public_json_round_trip_preserves_single_line_range() {
    let original = SourceCodeRange::new(PathBuf::from("src/main.rs"), 3, 3)
        .expect("single-line range should be valid");
    let json = serde_json::to_string(&original).expect("serialize range");
    let decoded: SourceCodeRange = serde_json::from_str(&json).expect("deserialize range");

    assert_eq!(decoded.path(), original.path());
    assert_eq!(decoded.line_start(), original.line_start());
    assert_eq!(decoded.line_end(), original.line_end());
}

#[test]
fn public_json_rejects_malformed_ranges() {
    let cases = [
        (
            "reversed lines",
            r#"{"path":"example.rs","line_start":3,"line_end":1}"#,
        ),
        ("missing path", r#"{"line_start":1,"line_end":3}"#),
        (
            "negative start",
            r#"{"path":"example.rs","line_start":-1,"line_end":3}"#,
        ),
        (
            "fractional start",
            r#"{"path":"example.rs","line_start":1.5,"line_end":3}"#,
        ),
        (
            "overflow start",
            r#"{"path":"example.rs","line_start":18446744073709551616,"line_end":3}"#,
        ),
    ];
    for (label, json) in cases {
        let result: Result<SourceCodeRange, serde_json::Error> = serde_json::from_str(json);
        assert!(result.is_err(), "case should be rejected: {label}");
    }
}

#[test]
fn public_json_accepts_nested_slash_separated_path() {
    let json = r#"{"path":"src/source/mod.rs","line_start":1,"line_end":1}"#;
    let range: SourceCodeRange = serde_json::from_str(json).expect("portable path is valid");
    assert_eq!(range.path(), PathBuf::from("src/source/mod.rs"));
}

#[test]
fn public_json_accepts_unicode_relative_path() {
    let json = r#"{"path":"src/données/café.rs","line_start":1,"line_end":1}"#;
    let range: SourceCodeRange = serde_json::from_str(json).expect("unicode path is valid");
    assert_eq!(range.path(), PathBuf::from("src/données/café.rs"));
}

#[test]
fn native_path_serializes_with_forward_slashes() {
    let native: PathBuf = ["src", "source", "mod.rs"].iter().collect();
    let range = SourceCodeRange::new(native, 1, 1).expect("native relative path is valid");
    let json = serde_json::to_string(&range).expect("serialize range");
    assert_eq!(
        json,
        r#"{"path":"src/source/mod.rs","line_start":1,"line_end":1}"#
    );
}

#[test]
fn public_json_rejects_non_portable_paths() {
    let cases = [
        ("backslash separator", r#"src\\main.rs"#),
        ("absolute", "/src/main.rs"),
        ("current directory", "./src/main.rs"),
        ("parent directory", "src/../main.rs"),
        ("empty segment", "src//main.rs"),
        ("trailing slash", "src/"),
        ("empty", ""),
    ];
    for (label, path) in cases {
        let json = format!(r#"{{"path":"{path}","line_start":1,"line_end":1}}"#);
        let result: Result<SourceCodeRange, serde_json::Error> = serde_json::from_str(&json);
        assert!(result.is_err(), "case should be rejected: {label}");
    }
}

#[test]
fn public_json_rejects_windows_drive_relative_path() {
    let json = r#"{"path":"C:outside.rs","line_start":1,"line_end":1}"#;
    let result: Result<SourceCodeRange, serde_json::Error> = serde_json::from_str(json);
    assert!(result.is_err());
}
