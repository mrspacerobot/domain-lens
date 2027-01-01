use std::fmt::{Display, Formatter};

use std::path::{Path, PathBuf};

use super::RepoPath;
use super::portable_path::{is_invalid_native_path, is_invalid_portable_text, to_portable_text};

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "SourceCodeRangeWire", into = "SourceCodeRangeWire")]
pub struct SourceCodeRange {
    path: PathBuf,
    line_start: usize,
    line_end: usize,
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct SourceCodeRangeWire {
    path: String,
    line_start: usize,
    line_end: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SourceCodeRangeError {
    StartLineMustBePositive,
    EndLinePrecedesStartLine,
    InvalidPath,
}

impl Display for SourceCodeRangeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StartLineMustBePositive => write!(f, "line start must be greater than zero"),
            Self::EndLinePrecedesStartLine => {
                write!(f, "line end must be greater than or equal to line start")
            }
            Self::InvalidPath => write!(f, "invalid source path"),
        }
    }
}

impl std::error::Error for SourceCodeRangeError {}

impl SourceCodeRange {
    pub fn new(
        path: PathBuf,
        line_start: usize,
        line_end: usize,
    ) -> Result<Self, SourceCodeRangeError> {
        if line_start == 0 {
            return Err(SourceCodeRangeError::StartLineMustBePositive);
        }
        if line_end < line_start {
            return Err(SourceCodeRangeError::EndLinePrecedesStartLine);
        }

        if is_invalid_native_path(&path) {
            return Err(SourceCodeRangeError::InvalidPath);
        }
        Ok(Self {
            path,
            line_start,
            line_end,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The path with `/` separators, as it appears in JSON.
    pub fn repo_path(&self) -> RepoPath {
        RepoPath::from_checked(to_portable_text(&self.path))
    }

    pub fn line_start(&self) -> usize {
        self.line_start
    }

    pub fn line_end(&self) -> usize {
        self.line_end
    }
}

impl TryFrom<SourceCodeRangeWire> for SourceCodeRange {
    type Error = SourceCodeRangeError;

    fn try_from(wire: SourceCodeRangeWire) -> Result<Self, Self::Error> {
        if is_invalid_portable_text(&wire.path) {
            return Err(SourceCodeRangeError::InvalidPath);
        }
        SourceCodeRange::new(PathBuf::from(wire.path), wire.line_start, wire.line_end)
    }
}

impl From<SourceCodeRange> for SourceCodeRangeWire {
    fn from(range: SourceCodeRange) -> Self {
        Self {
            path: to_portable_text(&range.path),
            line_start: range.line_start,
            line_end: range.line_end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE_PATH: &str = "example.rs";

    #[test]
    fn invalid_ranges_return_the_expected_error() {
        let cases = [
            (0, 1, SourceCodeRangeError::StartLineMustBePositive),
            (2, 1, SourceCodeRangeError::EndLinePrecedesStartLine),
        ];

        for (line_start, line_end, expected_error) in cases {
            let result = SourceCodeRange::new(PathBuf::from(EXAMPLE_PATH), line_start, line_end);

            assert_eq!(result.err(), Some(expected_error));
        }
    }

    #[test]
    fn valid_ranges_return_ok() {
        let cases = [(1, 3), (3, 3)];

        for (line_start, line_end) in cases {
            let range =
                SourceCodeRange::new(PathBuf::from(EXAMPLE_PATH), line_start, line_end).unwrap();

            assert_eq!(range.path(), PathBuf::from(EXAMPLE_PATH));
            assert_eq!(range.line_start(), line_start);
            assert_eq!(range.line_end(), line_end);
        }
    }
    #[test]
    fn check_error_messages_are_correct() {
        let cases = [
            (
                SourceCodeRangeError::StartLineMustBePositive,
                "line start must be greater than zero",
            ),
            (
                SourceCodeRangeError::EndLinePrecedesStartLine,
                "line end must be greater than or equal to line start",
            ),
            (SourceCodeRangeError::InvalidPath, "invalid source path"),
        ];

        for (error, error_message) in cases {
            assert_eq!(error.to_string(), error_message);
        }
    }
    #[test]
    fn valid_json_deserializes_to_range() {
        let json = r#"{"path":"example.rs","line_start":1,"line_end":3}"#;
        let range: SourceCodeRange = serde_json::from_str(json).expect("valid json");

        assert_eq!(range.path(), EXAMPLE_PATH);
        assert_eq!(range.line_start(), 1);
        assert_eq!(range.line_end(), 3);

        let serialized = serde_json::to_string(&range).expect("serialize range");
        let decoded: SourceCodeRange =
            serde_json::from_str(&serialized).expect("deserialize range");

        assert_eq!(decoded.path(), range.path());
        assert_eq!(decoded.line_start(), range.line_start());
        assert_eq!(decoded.line_end(), range.line_end());
    }

    #[test]
    fn invalid_json_ranges_are_rejected() {
        let cases = [
            (
                "zero start",
                r#"{"path":"example.rs","line_start":0,"line_end":3}"#,
            ),
            (
                "reversed lines",
                r#"{"path":"example.rs","line_start":3,"line_end":1}"#,
            ),
            ("missing path", r#"{"line_start":1,"line_end":3}"#),
            (
                "negative start",
                r#"{"path":"example.rs","line_start":-1,"line_end":3}"#,
            ),
        ];

        for (label, json) in cases {
            let result: Result<SourceCodeRange, serde_json::Error> = serde_json::from_str(json);
            assert!(result.is_err(), "case should be rejected: {label}");
        }
    }

    #[test]
    fn path_outside_of_root_is_rejected() {
        let source_code_range =
            SourceCodeRange::new(PathBuf::from("../importantDocumentFolder"), 1, 2);
        assert!(source_code_range.is_err());
    }

    #[test]
    fn rooted_path_is_rejected() {
        let result = SourceCodeRange::new(PathBuf::from("/outside.rs"), 1, 1);
        assert!(result.is_err());
    }

    #[test]
    fn empty_path_is_rejected() {
        let result = SourceCodeRange::new(PathBuf::new(), 1, 1);
        assert_eq!(result.err(), Some(SourceCodeRangeError::InvalidPath));
    }
}
