mod support;

use domain_lens::git::{Entry, Inventory, Label, NetChange, inventory};
use domain_lens::model::review::{
    CommitId, FileMode, FileState, FileVersion, IndexState, InventoryPath, Stage,
};
use support::matrix::{Expected, MANIFEST, Matrix};
use support::{git, runner};

fn list(matrix: &Matrix) -> Inventory {
    let head = git(&matrix.repo, &["rev-parse", "HEAD"]);
    let commit = |id: &str| CommitId::new(id).unwrap();
    let git = runner(&matrix.repo);
    inventory(&git, &matrix.repo, &commit(&matrix.base), &commit(&head)).unwrap()
}

/// One row in the manifest's notation.
#[derive(Debug, PartialEq, Eq)]
struct Row {
    path: String,
    from: Option<String>,
    versions: String,
    labels: String,
}

impl From<&Expected> for Row {
    fn from(expected: &Expected) -> Self {
        Self {
            path: expected.path.escape_ascii().to_string(),
            from: expected.from.map(|from| from.escape_ascii().to_string()),
            versions: expected.versions.to_owned(),
            labels: expected.labels.to_owned(),
        }
    }
}

impl From<&Entry> for Row {
    fn from(entry: &Entry) -> Self {
        let state = entry.state();
        let mut labels: Vec<&str> = entry.labels().into_iter().map(word).collect();
        if matches!(entry.net(), NetChange::Same(_)) {
            labels.push("no-net");
        }
        Self {
            path: text(state.path().unwrap()),
            from: entry.rename().map(|(from, _)| text(from)),
            versions: versions(state),
            labels: labels.join(" "),
        }
    }
}

fn text(path: &InventoryPath) -> String {
    let bytes = match path {
        InventoryPath::Portable { path } => path.as_str().as_bytes().to_vec(),
        InventoryPath::Unrepresentable(path) => path.raw_hex().to_bytes(),
    };
    bytes.escape_ascii().to_string()
}

fn word(label: Label) -> &'static str {
    match label {
        Label::Added => "added",
        Label::Deleted => "deleted",
        Label::Modified => "modified",
        Label::Renamed => "renamed",
        Label::ModeChanged => "mode",
        Label::TypeChanged => "type",
        Label::Binary => "binary",
        Label::UnsupportedEncoding => "encoding",
        Label::TooLarge => "too-large",
        Label::Conflicted => "conflicted",
        Label::Untracked => "untracked",
        Label::Unreadable => "unreadable",
        Label::Committed => "committed",
        Label::Staged => "staged",
        Label::Unstaged => "unstaged",
    }
}

fn versions(state: &FileState) -> String {
    let mut seen = Vec::new();
    let path = state.path().unwrap();
    let mut token = |stage: &Stage| match stage {
        Stage::Absent {} => "-".to_owned(),
        Stage::Present { file } => token(&mut seen, file, path),
        Stage::Unreadable { .. } => "?".to_owned(),
    };
    let base = token(state.base());
    let head = token(state.head());
    let index = match state.index() {
        IndexState::Absent {} => token(&Stage::Absent {}),
        IndexState::Present { file } => token(&Stage::Present { file: file.clone() }),
        IndexState::Unreadable { .. } => "?".to_owned(),
        IndexState::Conflicted(_) => "!".to_owned(),
    };
    let worktree = token(state.worktree());
    [base, head, index, worktree].join(" ")
}

/// Letters are handed out in order of first appearance.
fn token(seen: &mut Vec<String>, file: &FileVersion, listed: &InventoryPath) -> String {
    let id = file.content_id.as_str().to_owned();
    let position = seen.iter().position(|known| *known == id);
    let position = position.unwrap_or_else(|| {
        seen.push(id);
        seen.len() - 1
    });
    let mut token = char::from(b'a' + position as u8).to_string();
    token.push_str(match file.mode {
        FileMode::Regular => "",
        FileMode::Executable => "x",
        FileMode::Symlink => "l",
        FileMode::Submodule => "s",
    });
    if file.path != *listed {
        token.push('<');
    }
    token
}

/// The manifest is the reference, not any one of Git's comparisons.
#[test]
fn every_change_in_the_matrix_is_listed_and_nothing_else() {
    let matrix = Matrix::build();

    let inventory = list(&matrix);

    let found: Vec<Row> = inventory.entries.iter().map(Row::from).collect();
    let expected: Vec<Row> = MANIFEST.iter().map(Row::from).collect();
    for row in &expected {
        assert!(found.contains(row), "missing {row:?}\nfound {found:#?}");
    }
    assert_eq!(found, expected);
    assert_eq!(inventory.warnings, Vec::<String>::new());
}

/// Settings that alter what `git diff` and `git status` report.
#[test]
fn configuration_does_not_change_the_result() {
    let matrix = Matrix::build();
    let expected: Vec<Row> = MANIFEST.iter().map(Row::from).collect();
    for (key, value) in [
        ("diff.renames", "false"),
        ("diff.renameLimit", "1"),
        ("diff.ignoreSubmodules", "all"),
        ("diff.relative", "true"),
        ("diff.autoRefreshIndex", "false"),
        ("status.showUntrackedFiles", "no"),
        ("core.quotePath", "false"),
    ] {
        git(&matrix.repo, &["config", key, value]);
    }

    let found: Vec<Row> = list(&matrix).entries.iter().map(Row::from).collect();

    assert_eq!(found, expected);
}
