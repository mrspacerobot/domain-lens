//! Readable text for the change inventory: one line per file.

use domain_lens::git::{CONTENT_LIMIT, Entry, Inventory, Label, NetChange, Undone};
use domain_lens::model::review::{InventoryPath, UnrepresentableReason};

use super::report::printable;

pub fn render(inventory: &Inventory) -> String {
    let count = inventory.entries.len();
    let complete = inventory.warnings.is_empty();
    let mut text = format!("{:<12}{}\n", "Changes:", summary(count, complete));
    for entry in &inventory.entries {
        text.push_str(&file_lines(entry));
    }
    for warning in &inventory.warnings {
        text.push_str(&format!("Warning: {}\n", one_line(warning)));
    }
    text
}

fn summary(count: usize, complete: bool) -> String {
    match count {
        0 if !complete => {
            "no changes found in inspected paths. The scan was incomplete.".to_owned()
        }
        0 => "none; HEAD, the index and the working tree match the base".to_owned(),
        1 => "1 file".to_owned(),
        _ => format!("{count} files"),
    }
}

fn file_lines(entry: &Entry) -> String {
    let labels: Vec<String> = entry.labels().into_iter().map(words).collect();
    let mut lines = format!("  {}  [{}]\n", name(entry), labels.join(", "));
    if let Some(note) = net_note(entry.net()) {
        lines.push_str(&format!("      {note}\n"));
    }
    for reason in entry.unreadable_reasons() {
        lines.push_str(&format!("      Unreadable: {}\n", one_line(&reason)));
    }
    lines
}

fn name(entry: &Entry) -> String {
    match entry.rename() {
        Some((from, to)) => format!("{} -> {}", path(from), path(to)),
        None => entry.state().path().map(path).unwrap_or_default(),
    }
}

/// A name that is not UTF-8 also gets its bytes, since two of them can look
/// alike.
fn path(path: &InventoryPath) -> String {
    match path {
        InventoryPath::Portable { path } => printable(path.as_str()),
        InventoryPath::Unrepresentable(path) => {
            let shown = printable(path.display());
            match path.reason() {
                UnrepresentableReason::NotPortable => shown,
                UnrepresentableReason::NotUtf8 => {
                    format!("{shown} (bytes {})", path.raw_hex().as_str())
                }
            }
        }
    }
}

fn words(label: Label) -> String {
    let words = match label {
        Label::Added => "added",
        Label::Deleted => "deleted",
        Label::Modified => "modified",
        Label::Renamed => "renamed",
        Label::ModeChanged => "executable bit changed",
        Label::TypeChanged => "file type changed",
        Label::Binary => "binary",
        Label::UnsupportedEncoding => "not UTF-8 text",
        Label::TooLarge => {
            let mebibytes = CONTENT_LIMIT / (1024 * 1024);
            return format!("over {mebibytes} MiB, content not checked");
        }
        Label::Conflicted => "conflicted",
        Label::Untracked => "untracked",
        Label::Unreadable => "unreadable",
        Label::Committed => "committed",
        Label::Staged => "staged",
        Label::Unstaged => "unstaged",
    };
    words.to_owned()
}

/// What to say when there may be no difference to highlight.
fn net_note(net: NetChange) -> Option<String> {
    let undone = match net {
        NetChange::Differs => return None,
        NetChange::Unknown => {
            let note = "Net change unknown: a version needed to compare could not be read.";
            return Some(note.to_owned());
        }
        NetChange::Same(undone) => undone,
    };
    let explanation = match undone {
        Undone::Conflict => "the working file matches the base, but the conflict is unresolved",
        Undone::InIndex => "the working tree matches the base, but the index does not",
        Undone::InCommits => "the working tree matches the base, but HEAD does not",
    };
    Some(format!("No net change: {explanation}."))
}

fn one_line(message: &str) -> String {
    let lines: Vec<String> = message.lines().map(printable).collect();
    lines.join("; ")
}
