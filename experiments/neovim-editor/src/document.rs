//! The bytes of a source file as lines and the format needed to write the same
//! bytes back. Lines hold bytes, as Neovim reports them.

const BOM: &[u8] = b"\xef\xbb\xbf";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    /// Only when every newline is one. Mixed endings are `Lf`, which keeps each
    /// `\r` as part of its line.
    CrLf,
}

impl LineEnding {
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::Lf => b"\n",
            Self::CrLf => b"\r\n",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub ending: LineEnding,
    pub final_newline: bool,
    pub bom: bool,
    /// A single empty line is written as no bytes. An empty file and a file of
    /// one newline look the same in lines, so this records which it is.
    pub blank_is_empty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub lines: Vec<Vec<u8>>,
    pub format: Format,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    NotUtf8,
    Binary,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let reason = match self {
            Self::NotUtf8 => "it is not UTF-8",
            Self::Binary => "it holds NUL bytes, so it is not text",
        };
        write!(f, "the file is not opened, and not changed: {reason}")
    }
}

impl std::error::Error for Refusal {}

/// The text without its byte order mark, if that text can be edited safely.
pub fn text_of(bytes: &[u8]) -> Result<&str, Refusal> {
    let text = std::str::from_utf8(bytes.strip_prefix(BOM).unwrap_or(bytes));
    let text = text.map_err(|_| Refusal::NotUtf8)?;
    if text.contains('\0') {
        return Err(Refusal::Binary);
    }
    Ok(text)
}

impl Document {
    pub fn decode(bytes: &[u8]) -> Result<Self, Refusal> {
        let text = text_of(bytes)?;
        let ending = ending_of(text);
        let format = Format {
            ending,
            final_newline: text.is_empty() || text.ends_with('\n'),
            bom: bytes.starts_with(BOM),
            blank_is_empty: text.is_empty(),
        };
        let body = match text.ends_with('\n') {
            true => &text[..text.len() - ending.bytes().len()],
            false => text,
        };
        let separator = std::str::from_utf8(ending.bytes()).expect("ASCII");
        let lines = body.split(separator).map(|line| line.into()).collect();
        Ok(Self { lines, format })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        if self.format.bom {
            bytes.extend_from_slice(BOM);
        }
        if self.format.blank_is_empty && self.lines.len() == 1 && self.lines[0].is_empty() {
            return bytes;
        }
        let ending = self.format.ending.bytes();
        for (index, line) in self.lines.iter().enumerate() {
            if index > 0 {
                bytes.extend_from_slice(ending);
            }
            bytes.extend(line.iter().map(|&byte| from_neovim(byte)));
        }
        if self.format.final_newline {
            bytes.extend_from_slice(ending);
        }
        bytes
    }
}

/// Neovim writes a NUL inside a line as a newline.
fn from_neovim(byte: u8) -> u8 {
    if byte == b'\n' { 0 } else { byte }
}

fn ending_of(text: &str) -> LineEnding {
    let newlines = text.matches('\n').count();
    if newlines > 0 && newlines == text.matches("\r\n").count() {
        LineEnding::CrLf
    } else {
        LineEnding::Lf
    }
}
