//! Every state that short sequences of operations on a few names lead to. The
//! inventory depends on what the four representations hold, not on how they got
//! there, so each distinct state is built and listed once.
//!
//! The checks use only the states themselves and Git's renames for each single
//! step: every version of every changed path is in exactly one entry, a path on
//! both sides of a step stays in its entry, and an entry changes its path in a
//! step exactly when Git says the file was renamed there.

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::thread;

use domain_lens::git::Entry;
use domain_lens::model::review::{CommitId, IndexState, Stage};
use support::repo::Repo;
use support::{piped, runner};

const NAMES: [&str; 3] = ["a", "b", "c"];
/// Operations from the base. One more takes several times as long.
const DEPTH: usize = 3;

const FIRST: &str = "one\ntwo\nthree\nfour\nfive\nsix\n";
const ALIKE: &str = "one\ntwo\nthree\nfour\nfive\nSIX\n";
const UNLIKE: &str = "u\nv\nw\nx\ny\nz\n";
const RECREATED: &str = "something new\n";
const EDIT: &str = "edited\n";
/// The two files of each base: nothing alike, and nearly the same.
const BASES: [[&str; 2]; 2] = [[FIRST, UNLIKE], [FIRST, ALIKE]];

/// Name to content.
type Files = BTreeMap<&'static str, String>;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct State {
    head: Files,
    /// Without the intent-to-add entries, which hold nothing.
    index: Files,
    intended: BTreeSet<&'static str>,
    worktree: Files,
}

#[derive(Clone, Copy, Debug)]
enum Operation {
    GitMove(&'static str, &'static str),
    Move(&'static str, &'static str),
    Copy(&'static str, &'static str),
    Remove(&'static str),
    Edit(&'static str),
    Recreate(&'static str),
    Add(&'static str),
    IntendToAdd(&'static str),
    Commit,
}

fn operations() -> Vec<Operation> {
    use Operation::*;
    let mut all = vec![Commit];
    for from in NAMES {
        all.extend([
            Remove(from),
            Edit(from),
            Recreate(from),
            Add(from),
            IntendToAdd(from),
        ]);
        for to in NAMES.into_iter().filter(|to| *to != from) {
            all.extend([GitMove(from, to), Move(from, to), Copy(from, to)]);
        }
    }
    all
}

fn moved(files: &mut Files, from: &str, to: &'static str) {
    let content = files.remove(from).expect("the source was checked");
    files.insert(to, content);
}

impl State {
    fn tracked(&self, name: &str) -> bool {
        self.index.contains_key(name) || self.intended.contains(name)
    }

    /// The state afterwards, or `None` where the operation does not apply.
    fn after(&self, operation: Operation) -> Option<Self> {
        let mut next = self.clone();
        let on_disk = |name| self.worktree.contains_key(name);
        match operation {
            Operation::GitMove(from, to) => {
                let free = !on_disk(to) && !self.tracked(to);
                if !(free && on_disk(from) && self.index.contains_key(from)) {
                    return None;
                }
                moved(&mut next.index, from, to);
                moved(&mut next.worktree, from, to);
            }
            Operation::Move(from, to) => {
                if !on_disk(from) || on_disk(to) {
                    return None;
                }
                moved(&mut next.worktree, from, to);
            }
            Operation::Copy(from, to) => {
                if on_disk(to) {
                    return None;
                }
                next.worktree.insert(to, self.worktree.get(from)?.clone());
            }
            Operation::Remove(name) => {
                next.worktree.remove(name)?;
            }
            Operation::Edit(name) => {
                let content = next.worktree.get_mut(name)?;
                if content.ends_with(EDIT) {
                    return None;
                }
                content.push_str(EDIT);
            }
            Operation::Recreate(name) => {
                if on_disk(name) {
                    return None;
                }
                next.worktree.insert(name, RECREATED.to_owned());
            }
            Operation::Add(name) => {
                match self.worktree.get(name) {
                    Some(content) => next.index.insert(name, content.clone()),
                    None => next.index.remove(name),
                };
                next.intended.remove(name);
            }
            Operation::IntendToAdd(name) => {
                if !on_disk(name) || self.tracked(name) {
                    return None;
                }
                next.intended.insert(name);
            }
            Operation::Commit => next.head = self.index.clone(),
        }
        (next != *self).then_some(next)
    }
}

/// Every state within [`DEPTH`] operations of the base, and how to reach it.
fn reachable(base: &Files) -> BTreeMap<State, Vec<Operation>> {
    let start = State {
        head: base.clone(),
        index: base.clone(),
        intended: BTreeSet::new(),
        worktree: base.clone(),
    };
    let mut found = BTreeMap::from([(start.clone(), Vec::new())]);
    let mut latest = vec![start];
    for _ in 0..DEPTH {
        let mut further = Vec::new();
        for state in latest {
            let path = found[&state].clone();
            for operation in operations() {
                let Some(next) = state.after(operation) else {
                    continue;
                };
                found.entry(next.clone()).or_insert_with(|| {
                    further.push(next);
                    [&path[..], &[operation]].concat()
                });
            }
        }
        latest = further;
    }
    found
}

/// A repository that is put into one state after another.
struct Stand {
    repo: Repo,
    base: CommitId,
    /// Content to blob ID.
    ids: BTreeMap<String, String>,
}

impl Stand {
    fn new(base: &Files) -> Self {
        let files: Vec<_> = base
            .iter()
            .map(|(name, content)| (*name, content.as_str()))
            .collect();
        let repo = Repo::new(&files);
        let mut ids = BTreeMap::new();
        let contents = [FIRST, ALIKE, UNLIKE, RECREATED];
        let edited = contents.map(|content| format!("{content}{EDIT}"));
        for content in contents.map(str::to_owned).into_iter().chain(edited) {
            let arguments = ["hash-object", "-w", "--stdin"];
            let output = piped(&repo.dir, &arguments, content.as_bytes());
            let id = String::from_utf8(output.stdout).unwrap();
            ids.insert(content, id.trim().to_owned());
        }
        let base = repo.head();
        Self { repo, base, ids }
    }

    fn set_index(&self, files: &Files) {
        self.repo.git(&["read-tree", "--empty"]);
        let entries: String = files
            .iter()
            .map(|(name, content)| format!("100644 {}\t{name}\n", self.ids[content]))
            .collect();
        let arguments = ["update-index", "--index-info"];
        let output = piped(&self.repo.dir, &arguments, entries.as_bytes());
        assert!(output.status.success());
    }

    fn enter(&self, state: &State) {
        for name in NAMES {
            let _ = fs::remove_file(self.repo.dir.join(name));
        }
        self.set_index(&state.head);
        let tree = self.repo.git(&["write-tree"]);
        let parent = self.base.as_str();
        let commit = self
            .repo
            .git(&["commit-tree", &tree, "-p", parent, "-m", "state"]);
        self.repo.git(&["update-ref", "HEAD", &commit]);
        self.set_index(&state.index);
        for name in &state.intended {
            self.repo.write(name, b"intended\n");
            self.repo.git(&["add", "--intent-to-add", name]);
            fs::remove_file(self.repo.dir.join(name)).unwrap();
        }
        for (name, content) in &state.worktree {
            self.repo.write(name, content.as_bytes());
        }
    }

    /// Old name to new name, as Git pairs them in each of the three steps.
    fn renames(&self) -> [BTreeMap<String, String>; 3] {
        let base = self.base.as_str();
        let steps: [&[&str]; 3] = [
            &["diff-tree", "-r", "-M50%", "--name-status", base, "HEAD"],
            &[
                "diff",
                "--cached",
                "--ita-invisible-in-index",
                "-M50%",
                "--name-status",
                "HEAD",
            ],
            &["diff", "-M50%", "--name-status"],
        ];
        steps.map(|arguments| {
            let output = self.repo.git(arguments);
            let renames = output.lines().filter(|line| line.starts_with('R'));
            renames
                .map(|line| {
                    let mut names = line.split('\t').skip(1).map(str::to_owned);
                    (names.next().unwrap(), names.next().unwrap())
                })
                .collect()
        })
    }
}

/// Path and blob ID in the base, `HEAD`, index and working tree.
type Versions = [Option<(String, String)>; 4];

fn versions(entry: &Entry) -> Versions {
    let state = entry.state();
    let index = match state.index() {
        IndexState::Present { file } => Stage::Present { file: file.clone() },
        IndexState::Absent {} => Stage::Absent {},
        other => panic!("unexpected index state {other:?}"),
    };
    [state.base(), state.head(), &index, state.worktree()].map(|stage| {
        let file = stage.file()?;
        let path = file.path.portable().unwrap().as_str().to_owned();
        Some((path, file.content_id.as_str().to_owned()))
    })
}

/// The entry holding `path` in a representation.
fn holder(entries: &[Versions], representation: usize, path: &str) -> Option<usize> {
    entries.iter().position(|versions| {
        let version = versions[representation].as_ref();
        version.is_some_and(|(held, _)| held == path)
    })
}

fn check(stand: &Stand, base: &Files, state: &State, context: &str) {
    let inventory = stand.repo.list_with(&runner(&stand.repo.dir), &stand.base);
    let entries: Vec<Versions> = inventory.entries.iter().map(versions).collect();
    let all = [base, &state.head, &state.index, &state.worktree];

    let changed: Vec<&str> = NAMES
        .into_iter()
        .filter(|name| all.iter().any(|files| files.get(name) != base.get(name)))
        .collect();
    for (number, files) in all.iter().enumerate() {
        let mut listed: Vec<(String, String)> =
            entries.iter().filter_map(|v| v[number].clone()).collect();
        listed.sort();
        let expected: Vec<(String, String)> = changed
            .iter()
            .filter_map(|name| Some(((*name).to_owned(), stand.ids[files.get(name)?].clone())))
            .collect();
        assert_eq!(listed, expected, "representation {number}{context}");
    }

    for (step, renames) in stand.renames().iter().enumerate() {
        let (before, after) = (step, step + 1);
        let stays = |name: &&str| all[before].contains_key(name) && all[after].contains_key(name);
        for name in NAMES.into_iter().filter(stays) {
            let [first, second] = [before, after].map(|n| holder(&entries, n, name));
            assert_eq!(first, second, "{name} stays in step {step}{context}");
        }
        for (old, new) in renames {
            let first = holder(&entries, before, old);
            let second = holder(&entries, after, new);
            assert!(first.is_some(), "{old} is listed{context}");
            assert_eq!(first, second, "{old} -> {new} in step {step}{context}");
        }
        for versions in &entries {
            if let (Some((old, _)), Some((new, _))) = (&versions[before], &versions[after])
                && old != new
            {
                let paired = renames.get(old) == Some(new);
                // Moved back by hand: gone from the one name, and at the base
                // path again.
                let returned = !all[after].contains_key(old.as_str())
                    && versions[0].as_ref().is_some_and(|(path, _)| path == new);
                assert!(
                    paired || returned,
                    "{old} became {new} in step {step}{context}"
                );
            }
        }
    }
}

#[test]
fn every_short_sequence_keeps_each_version_in_its_place() {
    let workers = thread::available_parallelism().map_or(1, usize::from);
    let mut checked = 0;
    for contents in BASES {
        let base: Files = NAMES.into_iter().zip(contents.map(str::to_owned)).collect();
        let states: Vec<_> = reachable(&base).into_iter().collect();
        checked += states.len();
        thread::scope(|scope| {
            for share in states.chunks(states.len().div_ceil(workers)) {
                let base = &base;
                scope.spawn(move || {
                    let stand = Stand::new(base);
                    for (state, operations) in share {
                        stand.enter(state);
                        let context = format!("\nbase {base:?}\nafter {operations:?}");
                        check(&stand, base, state, &context);
                    }
                });
            }
        });
    }
    println!("{checked} states");
}
