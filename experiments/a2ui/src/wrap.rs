//! Wrapping by terminal columns.

/// Greedy word wrap by terminal columns. Long words are split.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(2);
    text.split('\n')
        .flat_map(|paragraph| wrap_paragraph(paragraph, width))
        .collect()
}

fn wrap_paragraph(paragraph: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in paragraph.split(' ') {
        add_word(&mut lines, word, width);
    }
    lines
}

fn add_word(lines: &mut Vec<String>, word: &str, width: usize) {
    let used = lines.last().map_or(0, |line| columns(line));
    let gap = usize::from(used > 0);
    if used + gap + columns(word) <= width {
        let line = lines.last_mut().expect("never empty");
        line.push_str(&" ".repeat(gap));
        line.push_str(word);
        return;
    }
    if used > 0 {
        lines.push(String::new());
    }
    for c in word.chars() {
        let line = lines.last_mut().expect("never empty");
        if columns(line) + columns(c.encode_utf8(&mut [0; 4])) > width {
            lines.push(String::new());
        }
        lines.last_mut().expect("never empty").push(c);
    }
}

pub fn columns(text: &str) -> usize {
    unicode_width::UnicodeWidthStr::width(text)
}
