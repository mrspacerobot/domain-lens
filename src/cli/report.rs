//! Readable text for an opened review.

use domain_lens::model::review::{BranchState, CommitId};
use domain_lens::review::{BaselineStatus, OpenedReview, SelectionStatus};

pub fn render(review: &OpenedReview) -> String {
    let context = &review.context;
    let branch = match &context.worktree.branch {
        BranchState::Named { name } => name.as_str(),
        BranchState::Detached {} => "(detached HEAD)",
    };
    let fields = [
        ("Repository", context.repository.common_dir.as_str()),
        ("Worktree", context.worktree.root.as_str()),
        ("Branch", branch),
        ("HEAD", review.head.as_str()),
        ("Target", context.selected_target.as_str()),
        ("Base", context.resolved_baseline.as_str()),
    ];
    let mut text: String = fields
        .iter()
        .map(|(label, value)| format!("{:<12}{}\n", format!("{label}:"), printable(value)))
        .collect();
    text.push_str(&selection_line(&review.selection));
    text.push_str(&baseline_note(&review.baseline));
    text
}

fn selection_line(status: &SelectionStatus) -> String {
    let description = match status {
        SelectionStatus::Saved => "saved for this branch and worktree".to_owned(),
        SelectionStatus::Reused => "reused".to_owned(),
        SelectionStatus::Replaced { target, baseline } => replaced(target.as_str(), baseline),
        SelectionStatus::NotStored => {
            "not stored; a detached HEAD needs --target each time".to_owned()
        }
    };
    format!("Selection:  {description}\n")
}

fn replaced(target: &str, baseline: &CommitId) -> String {
    format!(
        "saved, replacing target {} with base {}",
        printable(target),
        baseline.as_str()
    )
}

fn baseline_note(status: &BaselineStatus) -> String {
    match status {
        BaselineStatus::Current => String::new(),
        BaselineStatus::Changed(base) => format!(
            "Note: the merge base is now {}. The stored base is still in use; \
             run with --reset-base to adopt the new one.\n",
            base.as_str()
        ),
        BaselineStatus::Unchecked(reason) => format!(
            "Note: the stored base is still in use, but the current merge base \
             could not be checked: {}\n",
            printable_lines(reason)
        ),
    }
}

/// Keeps a message's own line breaks and indents the lines after the first.
pub fn printable_lines(text: &str) -> String {
    let lines: Vec<String> = text.lines().map(printable).collect();
    lines.join("\n  ")
}

/// Keeps a path, ref or message from controlling the terminal or from looking
/// like different text.
pub(super) fn printable(text: &str) -> String {
    text.chars()
        .map(|c| match c.is_control() || is_unseen(c) {
            true => c.escape_default().to_string(),
            false => c.to_string(),
        })
        .collect()
}

/// Bidirectional controls, invisible format characters and the Unicode line
/// and paragraph separators, none of which `char::is_control` covers.
fn is_unseen(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{61c}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e007f}'
    )
}
