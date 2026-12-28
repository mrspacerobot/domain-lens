//! The disposable copy: where it may be, what saving touches, what is removed.

mod common;

use std::fs;
use std::path::Path;

use common::Scratch;
use inline_editor::fixture::Fixture;

#[test]
fn drop_removes_the_copy_and_its_directory() {
    let scratch = Scratch::new("drop");
    let fixture = Fixture::create(&scratch.0, b"a").expect("fixture");
    assert_eq!(scratch.entries(), 1);
    drop(fixture);
    assert_eq!(scratch.entries(), 0);
}

#[test]
fn drop_leaves_files_it_did_not_create() {
    let scratch = Scratch::new("foreign");
    let fixture = Fixture::create(&scratch.0, b"a").expect("fixture");
    let directory = fixture.path().parent().expect("directory").to_owned();
    let foreign = directory.join("not-ours");
    fs::write(&foreign, b"keep me").expect("write");
    drop(fixture);
    assert_eq!(fs::read(&foreign).expect("still there"), b"keep me");
    fs::remove_file(foreign).expect("cleanup");
    fs::remove_dir(directory).expect("cleanup");
}

#[test]
fn a_directory_inside_a_repository_is_refused() {
    let inside = Path::new(env!("CARGO_MANIFEST_DIR"));
    let error = Fixture::create(inside, b"a").expect_err("refused");
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
}

#[test]
fn save_replaces_a_planted_symlink_instead_of_following_it() {
    let scratch = Scratch::new("symlink");
    let victim = scratch.0.join("victim");
    fs::write(&victim, b"original").expect("write");
    let fixture = Fixture::create(&scratch.0, b"a").expect("fixture");
    fs::remove_file(fixture.path()).expect("remove");
    std::os::unix::fs::symlink(&victim, fixture.path()).expect("link");
    fixture.save(b"edited").expect("save");
    assert_eq!(fs::read(&victim).expect("victim"), b"original");
    assert_eq!(fs::read(fixture.path()).expect("copy"), b"edited");
    drop(fixture);
    fs::remove_file(victim).expect("cleanup");
}

#[test]
fn the_demo_leaves_the_repository_example_untouched() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/ski_flow.py");
    let before = fs::read(&example).expect("example");
    let text = String::from_utf8(before.clone()).expect("UTF-8");
    let mut h = common::Harness::new("example", &text, &text);
    h.typed("edited ");
    let saved = h.saved_bytes();
    assert!(saved.starts_with(b"edited \"\"\"Fictional"));
    assert_eq!(fs::read(&example).expect("example"), before);
}
