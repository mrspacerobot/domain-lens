//! Object IDs for working tree content, computed by Git.

use std::ffi::OsString;

use super::draft::unreadable_reason;
use super::error::InventoryError;
use super::records::object_id;
use crate::git::context::os_string;
use crate::git::{Git, GitOutput};
use crate::model::NonBlankText;

/// Keeps one command line well below the operating system's argument limit.
const BATCH_BYTES: usize = 32 * 1024;

#[derive(Clone, Copy)]
pub(super) enum Conversion {
    /// What `git add` would do: line endings, encodings and clean filters.
    Git,
    None,
}

/// An ID, or why the file could not be read.
pub(super) type Hashed = Result<String, NonBlankText>;

/// One result for each path, in order.
pub(super) fn files(
    git: &Git,
    paths: &[&[u8]],
    conversion: Conversion,
) -> Result<Vec<Hashed>, InventoryError> {
    let mut results = Vec::with_capacity(paths.len());
    for batch in batches(paths) {
        match together(git, batch, conversion)? {
            Ok(ids) => results.extend(ids.into_iter().map(Ok)),
            // One file spoils the command, so find out which.
            Err(_) => {
                for path in batch {
                    results.push(alone(git, path, conversion)?);
                }
            }
        }
    }
    Ok(results)
}

/// The ID of a blob holding exactly `content`.
pub(super) fn bytes(git: &Git, content: &[u8]) -> Result<String, InventoryError> {
    let arguments = ["hash-object", "--stdin"];
    let output = git.run_with_input(&arguments, content)?.into_success()?;
    let line = output.stdout.trim_ascii_end();
    object_id(line).ok_or_else(|| InventoryError::malformed("object ID", line))
}

fn batches<'a>(paths: &'a [&'a [u8]]) -> impl Iterator<Item = &'a [&'a [u8]]> {
    let mut rest = paths;
    std::iter::from_fn(move || {
        let mut size = 0;
        let fits = rest.iter().take_while(|path| {
            size += path.len() + 1;
            size <= BATCH_BYTES
        });
        let count = fits.count().max(1).min(rest.len());
        let (batch, remaining) = rest.split_at(count);
        rest = remaining;
        (!batch.is_empty()).then_some(batch)
    })
}

/// Every ID, or Git's message when any of the files could not be read or
/// converted.
fn together(
    git: &Git,
    paths: &[&[u8]],
    conversion: Conversion,
) -> Result<Result<Vec<String>, String>, InventoryError> {
    let output = hash(git, paths, conversion)?;
    if !succeeded(&output) {
        return Ok(Err(output.stderr_text()));
    }
    let lines = output.stdout.split(|byte| *byte == b'\n');
    let ids: Vec<String> = lines.filter_map(object_id).collect();
    if ids.len() != paths.len() {
        return Err(InventoryError::malformed("object IDs", &output.stdout));
    }
    Ok(Ok(ids))
}

fn alone(git: &Git, path: &[u8], conversion: Conversion) -> Result<Hashed, InventoryError> {
    Ok(match together(git, &[path], conversion)? {
        Ok(mut ids) => Ok(ids.remove(0)),
        Err(message) => Err(unreadable_reason(message)),
    })
}

fn hash(git: &Git, paths: &[&[u8]], conversion: Conversion) -> Result<GitOutput, InventoryError> {
    let mut arguments = vec![OsString::from("hash-object")];
    if matches!(conversion, Conversion::None) {
        arguments.push(OsString::from("--no-filters"));
    }
    arguments.push(OsString::from("--"));
    arguments.extend(paths.iter().map(|path| os_string(path)));
    Ok(git.run(&arguments)?)
}

/// A filter that is not marked as required only gets a message when it fails,
/// and the unconverted content is hashed instead.
fn succeeded(output: &GitOutput) -> bool {
    output.status.success() && !output.stderr_text().contains("external filter")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batches_keep_every_path_in_order() {
        let long = vec![b'a'; BATCH_BYTES];
        for count in [0, 1, 3] {
            let paths = vec![long.as_slice(); count];
            assert_eq!(batches(&paths).count(), count);
        }
        let short: Vec<&[u8]> = vec![b"a"; BATCH_BYTES];
        let sizes: Vec<usize> = batches(&short).map(<[_]>::len).collect();
        assert_eq!(sizes, [BATCH_BYTES / 2, BATCH_BYTES / 2]);
    }
}
