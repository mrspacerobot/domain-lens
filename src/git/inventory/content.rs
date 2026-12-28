//! Whether content is text, reading no more of it than needed.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use super::draft::unreadable_reason;
use super::error::InventoryError;
use super::records::object_id;
use crate::git::Git;
use crate::model::NonBlankText;

/// Larger content is not examined. It is listed as too large and counts as
/// binary.
pub const CONTENT_LIMIT: usize = 8 * 1024 * 1024;
/// How far Git looks for a NUL byte before calling content binary.
const BINARY_PROBE: usize = 8000;
/// How much blob content is held in memory at once, unless one blob is larger.
const BLOB_BATCH_BYTES: usize = 4 * CONTENT_LIMIT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Content {
    Text,
    Binary,
    UnsupportedEncoding,
    TooLarge,
}

pub(super) type Classified = BTreeMap<String, Result<Content, NonBlankText>>;

pub(super) fn of_bytes(bytes: &[u8]) -> Content {
    if bytes.len() > CONTENT_LIMIT {
        Content::TooLarge
    } else if bytes[..bytes.len().min(BINARY_PROBE)].contains(&0) {
        Content::Binary
    } else if std::str::from_utf8(bytes).is_err() {
        Content::UnsupportedEncoding
    } else {
        Content::Text
    }
}

pub(super) fn of_file(path: &Path) -> std::io::Result<Content> {
    let mut bytes = Vec::new();
    let one_too_many = CONTENT_LIMIT as u64 + 1;
    File::open(path)?
        .take(one_too_many)
        .read_to_end(&mut bytes)?;
    Ok(of_bytes(&bytes))
}

/// Classifies stored blobs, each named once.
pub(super) fn of_blobs(git: &Git, ids: &[String]) -> Result<Classified, InventoryError> {
    let mut classified = Classified::new();
    let mut batch = Vec::new();
    let mut batch_bytes = 0;
    for (id, size) in ids.iter().zip(sizes(git, ids)?) {
        match size {
            Err(reason) => {
                classified.insert(id.clone(), Err(reason));
            }
            Ok(size) if size > CONTENT_LIMIT => {
                classified.insert(id.clone(), Ok(Content::TooLarge));
            }
            Ok(size) => {
                batch.push(id.as_str());
                batch_bytes += size;
            }
        }
        if batch_bytes >= BLOB_BATCH_BYTES {
            read_blobs(git, &batch, &mut classified)?;
            batch.clear();
            batch_bytes = 0;
        }
    }
    read_blobs(git, &batch, &mut classified)?;
    Ok(classified)
}

/// The output, or Git's message when it could not get through the objects.
fn cat_file(
    git: &Git,
    mode: &str,
    ids: &[&str],
) -> Result<Result<Vec<u8>, NonBlankText>, InventoryError> {
    let input: String = ids.iter().map(|id| format!("{id}\n")).collect();
    let arguments = ["cat-file", mode];
    let output = git.run_with_input(&arguments, input.as_bytes())?;
    if output.status.success() {
        return Ok(Ok(output.stdout));
    }
    Ok(Err(unreadable_reason(output.stderr_text())))
}

/// The size of an object, or why it cannot be read.
type Size = Result<usize, NonBlankText>;

/// One damaged object stops the whole batch, so then each is asked on its own.
fn sizes(git: &Git, ids: &[String]) -> Result<Vec<Size>, InventoryError> {
    let names: Vec<&str> = ids.iter().map(String::as_str).collect();
    if let Ok(output) = cat_file(git, "--batch-check", &names)? {
        return parse_sizes(&output, ids.len());
    }
    let alone = names.iter().map(|id| {
        Ok(match cat_file(git, "--batch-check", &[id])? {
            Ok(output) => parse_sizes(&output, 1)?.remove(0),
            Err(reason) => Err(reason),
        })
    });
    alone.collect()
}

fn parse_sizes(output: &[u8], count: usize) -> Result<Vec<Size>, InventoryError> {
    let lines: Vec<&[u8]> = output.split_inclusive(|byte| *byte == b'\n').collect();
    if lines.len() != count {
        return Err(InventoryError::malformed("object sizes", output));
    }
    lines.into_iter().map(size).collect()
}

/// `id type size` or `id missing`.
fn size(line: &[u8]) -> Result<Size, InventoryError> {
    let malformed = || InventoryError::malformed("object sizes", line);
    let text = std::str::from_utf8(line).map_err(|_| malformed())?;
    let text = text.strip_suffix('\n').ok_or_else(malformed)?;
    if text.ends_with(" missing") {
        return Ok(Err(unreadable_reason(
            "the object is not in the repository",
        )));
    }
    let size = text.rsplit(' ').next().ok_or_else(malformed)?;
    size.parse().map(Ok).map_err(|_| malformed())
}

fn read_blobs(git: &Git, ids: &[&str], into: &mut Classified) -> Result<(), InventoryError> {
    if ids.is_empty() {
        return Ok(());
    }
    match cat_file(git, "--batch", ids)? {
        Ok(output) => classify_blobs(&output, ids, into),
        Err(reason) if ids.len() == 1 => {
            into.insert(ids[0].to_owned(), Err(reason));
            Ok(())
        }
        Err(_) => ids.iter().try_for_each(|id| read_blobs(git, &[id], into)),
    }
}

fn classify_blobs(
    output: &[u8],
    ids: &[&str],
    into: &mut Classified,
) -> Result<(), InventoryError> {
    let mut rest = output;
    for id in ids {
        let (content, after) =
            blob(rest).ok_or_else(|| InventoryError::malformed("object content", id.as_bytes()))?;
        into.insert((*id).to_owned(), Ok(of_bytes(content)));
        rest = after;
    }
    Ok(())
}

/// Splits `id type size\n`, that many bytes and a newline off the front.
fn blob(output: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = output.iter().position(|byte| *byte == b'\n')?;
    let mut header = output[..end].split(|byte| *byte == b' ');
    object_id(header.next()?)?;
    let size: usize = std::str::from_utf8(header.nth(1)?).ok()?.parse().ok()?;
    let (content, rest) = output[end + 1..].split_at_checked(size)?;
    Some((content, rest.strip_prefix(b"\n")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_is_classified() {
        let late_nul = [vec![b'a'; BINARY_PROBE], vec![0]].concat();
        let cases = [
            (&b""[..], Content::Text),
            (b"text\r\n", Content::Text),
            (b"a\0b", Content::Binary),
            (b"caf\xe9", Content::UnsupportedEncoding),
            (&late_nul, Content::Text),
        ];
        for (bytes, expected) in cases {
            assert_eq!(of_bytes(bytes), expected);
        }
        assert_eq!(of_bytes(&vec![b'a'; CONTENT_LIMIT + 1]), Content::TooLarge);
    }

    #[test]
    fn a_cut_off_blob_is_not_read() {
        let header = "0123456789012345678901234567890123456789 blob 3\n";
        for rest in ["", "ab", "abc"] {
            assert_eq!(blob(format!("{header}{rest}").as_bytes()), None);
        }
        let whole = format!("{header}abc\n");
        assert_eq!(blob(whole.as_bytes()), Some((&b"abc"[..], &b""[..])));
    }
}
