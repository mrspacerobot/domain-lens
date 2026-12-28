//! Positions in the exact source string. A position is a byte offset on a
//! grapheme boundary; "\r\n" is one grapheme, so a cursor never splits it.

use unicode_segmentation::UnicodeSegmentation;

pub fn previous(text: &str, position: usize) -> usize {
    let last = text[..position].graphemes(true).next_back();
    position - last.map_or(0, str::len)
}

pub fn next(text: &str, position: usize) -> usize {
    let first = text[position..].graphemes(true).next();
    position + first.map_or(0, str::len)
}

/// Moves a position that an edit left inside a grapheme to the end of it.
pub fn snap(text: &str, position: usize) -> usize {
    // Graphemes never span lines, so the line's start is a safe place to begin.
    let start = line_start(text, position);
    let graphemes = text[start..].grapheme_indices(true);
    let mut boundaries = graphemes.map(|(at, _)| start + at);
    boundaries.find(|at| *at >= position).unwrap_or(text.len())
}

pub fn line_start(text: &str, position: usize) -> usize {
    text[..position].rfind('\n').map_or(0, |at| at + 1)
}

/// The end of the line's content, before its "\n" or "\r\n".
pub fn line_end(text: &str, position: usize) -> usize {
    let Some(found) = text[position..].find('\n') else {
        return text.len();
    };
    let newline = position + found;
    newline - usize::from(text[..newline].ends_with('\r'))
}

/// Where the last line starts. A final newline does not begin another one.
pub fn last_line_start(text: &str) -> usize {
    line_start(text, text.len() - usize::from(text.ends_with('\n')))
}

/// The start of the following line, or the end of the text.
pub fn next_line_start(text: &str, position: usize) -> usize {
    let found = text[position..].find('\n');
    found.map_or(text.len(), |at| position + at + 1)
}

/// Zero-based number of the line that holds `position`.
pub fn line_index(text: &str, position: usize) -> usize {
    text[..position].matches('\n').count()
}

/// Byte offset where line `index` starts, or the end of the text.
pub fn line_offset(text: &str, index: usize) -> usize {
    let lines = text.split_inclusive('\n').take(index);
    lines.map(str::len).sum()
}

/// A line without its terminator.
pub fn content(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

pub fn word_right(text: &str, position: usize) -> usize {
    let mut words = text[position..].unicode_word_indices();
    let found = words.find(|(at, _)| *at > 0);
    found.map_or(text.len(), |(at, _)| position + at)
}

pub fn word_left(text: &str, position: usize) -> usize {
    let found = text[..position].unicode_word_indices().next_back();
    found.map_or(0, |(at, _)| at)
}
