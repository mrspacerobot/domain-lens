mod support;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use support::matrix::{MANIFEST, Matrix, manifest};

#[test]
fn the_manifest_is_sorted_and_names_each_path_once() {
    let paths: Vec<_> = MANIFEST.iter().map(|expected| expected.path).collect();

    assert!(paths.is_sorted_by(|first, second| first < second));
}

/// Catches a row whose working tree column disagrees with what the builder
/// left on disk.
#[test]
fn the_manifest_agrees_with_the_files_on_disk() {
    let matrix = Matrix::build();

    for expected in manifest() {
        let path = matrix.repo.join(OsStr::from_bytes(expected.path));
        let on_disk = path.symlink_metadata().is_ok_and(|found| {
            // A directory counts only as the nested repository it holds.
            !found.is_dir() || path.join(".git").exists()
        });
        let listed = !expected.versions.ends_with(" -") && expected.path != b"skip-staged.txt";
        assert_eq!(on_disk, listed, "{}", expected.path.escape_ascii());
    }
}
