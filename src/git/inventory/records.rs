//! Parses Git's NUL-delimited output as bytes.

use super::error::InventoryError;
use crate::model::review::FileMode;

/// A blob or submodule commit as Git stores it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stored {
    pub oid: String,
    pub mode: FileMode,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct TreeRecord {
    pub path: Vec<u8>,
    pub stored: Stored,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct IndexRecord {
    pub path: Vec<u8>,
    pub stored: Stored,
    /// Zero, or the side of a conflict: 1 ancestor, 2 ours, 3 theirs.
    pub stage: u8,
    pub assume_unchanged: bool,
    pub skip_worktree: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct StatusRecord {
    pub status: u8,
    pub path: Vec<u8>,
    /// The new path of a rename.
    pub renamed_to: Option<Vec<u8>>,
}

const TYPE_BITS: u32 = 0o170_000;
const REGULAR_TYPE: u32 = 0o100_000;
const SYMLINK_TYPE: u32 = 0o120_000;
const SUBMODULE_TYPE: u32 = 0o160_000;
const OWNER_EXECUTE: u32 = 0o100;

/// The NUL-terminated fields. Output that does not end in NUL was cut off.
pub(super) fn fields<'a>(
    what: &'static str,
    output: &'a [u8],
) -> Result<Vec<&'a [u8]>, InventoryError> {
    if output.is_empty() {
        return Ok(Vec::new());
    }
    let body = output
        .strip_suffix(b"\0")
        .ok_or_else(|| InventoryError::malformed(what, output))?;
    Ok(body.split(|byte| *byte == 0).collect())
}

/// `ls-tree -r -z`: `mode type id<TAB>path`.
pub(super) fn tree(output: &[u8]) -> Result<Vec<TreeRecord>, InventoryError> {
    const WHAT: &str = "tree listing";
    let parse = |record: &[u8]| {
        let (details, path) = split_path(record)?;
        let [mode, _kind, oid] = words(details)?;
        let stored = stored(mode, oid)?;
        Some(TreeRecord { path, stored })
    };
    let records = fields(WHAT, output)?.into_iter();
    records
        .map(|record| parse(record).ok_or_else(|| InventoryError::malformed(WHAT, record)))
        .collect()
}

/// `ls-files -v --stage -z`: `tag mode id stage<TAB>path`.
pub(super) fn index(output: &[u8]) -> Result<Vec<IndexRecord>, InventoryError> {
    const WHAT: &str = "index listing";
    let parse = |record: &[u8]| {
        let (details, path) = split_path(record)?;
        let [tag, mode, oid, stage] = words(details)?;
        let &[tag] = tag else { return None };
        Some(IndexRecord {
            path,
            stored: stored(mode, oid)?,
            stage: std::str::from_utf8(stage).ok()?.parse().ok()?,
            // `-v` prints the tag in lower case for assume-unchanged.
            assume_unchanged: tag.is_ascii_lowercase(),
            skip_worktree: tag.eq_ignore_ascii_case(&b'S'),
        })
    };
    let records = fields(WHAT, output)?.into_iter();
    records
        .map(|record| parse(record).ok_or_else(|| InventoryError::malformed(WHAT, record)))
        .collect()
}

/// `--name-status -z`: a status, then one path, or two for a rename.
pub(super) fn statuses(output: &[u8]) -> Result<Vec<StatusRecord>, InventoryError> {
    const WHAT: &str = "comparison";
    let mut fields = fields(WHAT, output)?.into_iter();
    let mut records = Vec::new();
    while let Some(status) = fields.next() {
        let malformed = || InventoryError::malformed(WHAT, status);
        let letter = *status.first().ok_or_else(malformed)?;
        let mut path = || match fields.next() {
            Some(path) if !path.is_empty() => Ok(path.to_vec()),
            _ => Err(malformed()),
        };
        records.push(StatusRecord {
            status: letter,
            path: path()?,
            renamed_to: (letter == b'R').then(path).transpose()?,
        });
    }
    Ok(records)
}

/// Object IDs have 40 or 64 lowercase hexadecimal digits.
pub(super) fn object_id(text: &[u8]) -> Option<String> {
    let hex = text
        .iter()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    let id = String::from_utf8_lossy(text).into_owned();
    (matches!(text.len(), 40 | 64) && hex).then_some(id)
}

fn split_path(record: &[u8]) -> Option<(&[u8], Vec<u8>)> {
    let tab = record.iter().position(|byte| *byte == b'\t')?;
    let path = &record[tab + 1..];
    (!path.is_empty()).then(|| (&record[..tab], path.to_vec()))
}

/// Exactly `N` space-separated words.
fn words<const N: usize>(text: &[u8]) -> Option<[&[u8]; N]> {
    let words: Vec<&[u8]> = text.split(|byte| *byte == b' ').collect();
    words.try_into().ok()
}

fn stored(mode: &[u8], oid: &[u8]) -> Option<Stored> {
    let mode = u32::from_str_radix(std::str::from_utf8(mode).ok()?, 8).ok()?;
    Some(Stored {
        oid: object_id(oid)?,
        mode: file_mode(mode)?,
    })
}

pub(super) fn file_mode(mode: u32) -> Option<FileMode> {
    match mode & TYPE_BITS {
        REGULAR_TYPE if mode & OWNER_EXECUTE != 0 => Some(FileMode::Executable),
        REGULAR_TYPE => Some(FileMode::Regular),
        SYMLINK_TYPE => Some(FileMode::Symlink),
        SUBMODULE_TYPE => Some(FileMode::Submodule),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789012345678901234567890123456789";

    #[test]
    fn no_one_and_many_statuses_are_read() {
        assert_eq!(statuses(b"").unwrap(), []);
        assert_eq!(statuses(b"M\0a\0").unwrap().len(), 1);

        let records = statuses(b"R087\0old\tname\0new\nname\0D\0gone\0").unwrap();

        assert_eq!(records[0].path, b"old\tname");
        assert_eq!(records[0].renamed_to.as_deref(), Some(&b"new\nname"[..]));
        assert_eq!(records[1].status, b'D');
        assert_eq!(records[1].renamed_to, None);
    }

    #[test]
    fn cut_off_comparisons_are_errors() {
        for output in [
            &b"M"[..],
            b"M\0",
            b"M\0a",
            b"R100\0old\0",
            b"\0a\0",
            b"M\0\0",
        ] {
            let error = statuses(output).unwrap_err().to_string();
            assert!(error.contains("comparison"), "{error}");
        }
    }

    #[test]
    fn index_records_carry_stage_and_flags() {
        let output = format!(
            "h 100755 {ID} 0\ta b\0S 120000 {ID} 0\tc\0M 100644 {ID} 3\td\0s 160000 {ID} 0\te\0"
        );

        let records = index(output.as_bytes()).unwrap();

        let flags: Vec<_> = records
            .iter()
            .map(|r| (r.assume_unchanged, r.skip_worktree, r.stage))
            .collect();
        assert_eq!(
            flags,
            [
                (true, false, 0),
                (false, true, 0),
                (false, false, 3),
                (true, true, 0)
            ]
        );
        assert_eq!(records[0].stored.mode, FileMode::Executable);
        assert_eq!(records[0].path, b"a b");
    }

    #[test]
    fn malformed_listings_are_errors() {
        let cases = [
            format!("100644 blob {ID}\0"),
            format!("100644 blob {ID}\t\0"),
            "100644 blob\ta\0".to_owned(),
            "100644 blob 1234\ta\0".to_owned(),
            format!("040000 tree {ID}\ta\0"),
            format!("100644 blob {ID}\ta"),
        ];
        for output in cases {
            assert!(tree(output.as_bytes()).is_err(), "{output:?}");
        }
        assert!(index(format!("H 100644 {ID}\ta\0").as_bytes()).is_err());
    }
}
