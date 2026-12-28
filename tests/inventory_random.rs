//! Random histories on a few files, checked against a model that only knows
//! what each operation does to the four representations. Which versions belong
//! together is checked against the renames Git itself reports. The seed is
//! fixed, so a failure repeats.

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::{Duration, UNIX_EPOCH};

use domain_lens::git::{Entry, Inventory, NetChange};
use domain_lens::model::review::{CommitId, IndexState, Stage};
use support::repo::{Repo, path};

const SEED: u64 = 0x5eed_1dea_0f10_cafe;
const HISTORIES: u64 = 250;
const STEPS: usize = 14;
/// Histories of mostly moves and copies, where versions are easily misplaced.
const MOVE_HISTORIES: u64 = 400;
const MOVE_STEPS: usize = 7;
const FILES: [&str; 4] = ["a.txt", "b.txt", "c.txt", "dir/d.txt"];
/// Few, so that changes are often undone and files are often copies, and long
/// enough that the first three are alike for rename detection.
const CONTENTS: [&str; 5] = [
    "one\ntwo\nthree\nfour\nfive\nsix\n",
    "one\ntwo\nthree\nfour\nfive\nSIX\n",
    "one\ntwo\nthree\nfour\nfive\nsix\nseven\n",
    "something else entirely\n",
    "",
];

/// Path to an index into [`CONTENTS`].
type Files = BTreeMap<&'static str, usize>;

#[derive(Default)]
struct Model {
    base: Files,
    head: Files,
    index: Files,
    worktree: Files,
}

/// Xorshift, to need no crate.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }
}

struct History {
    repo: Repo,
    model: Model,
    base: CommitId,
    steps: Vec<String>,
    touches: u64,
    /// Git's blob ID of each content.
    ids: Vec<String>,
}

impl History {
    fn new(random: &mut Random, ids: &[String]) -> Self {
        let mut base = Files::new();
        for file in FILES {
            if random.below(4) > 0 {
                base.insert(file, random.below(CONTENTS.len()));
            }
        }
        Self::from_base(base, ids)
    }

    /// Two files that are nothing alike, so that each move can be followed.
    fn with_two_files(random: &mut Random, ids: &[String]) -> Self {
        let first = random.below(FILES.len());
        let second = (first + 1 + random.below(FILES.len() - 1)) % FILES.len();
        Self::from_base(Files::from([(FILES[first], 0), (FILES[second], 3)]), ids)
    }

    fn from_base(base: Files, ids: &[String]) -> Self {
        let mut model = Model {
            base,
            ..Model::default()
        };
        let files: Vec<_> = model
            .base
            .iter()
            .map(|(file, content)| (*file, CONTENTS[*content]))
            .collect();
        let repo = Repo::new(&files);
        model.head = model.base.clone();
        model.index = model.base.clone();
        model.worktree = model.base.clone();
        let base = repo.head();
        let steps = vec![format!("base {:?}", model.base)];
        Self {
            repo,
            model,
            base,
            steps,
            touches: 0,
            ids: ids.to_vec(),
        }
    }

    /// Performs one operation, or none where it does not apply.
    fn step(&mut self, random: &mut Random) {
        let file = FILES[random.below(FILES.len())];
        let other = FILES[random.below(FILES.len())];
        let content = random.below(CONTENTS.len());
        let operation = random.below(16);
        self.steps
            .push(format!("{operation}: {file} {other} {content}"));
        // Staging, committing and restoring come up more often, since it takes
        // all three to leave a change only in `HEAD`.
        match operation {
            0 | 1 => self.write(file, content),
            2 => self.delete(file),
            3..=5 => self.stage(file),
            6 | 7 => self.commit(),
            8 | 9 => self.restore_from_base(file),
            10 => self.git_mv(file, other),
            11 => self.plain_mv(file, other),
            12 => self.restore_from_index(file),
            13 => self.unstage(file),
            14 => self.remove_from_index(file),
            _ => self.touch(file),
        }
    }

    /// Like [`History::step`], but mostly moving files about, and picking names
    /// that let each move happen.
    fn move_step(&mut self, random: &mut Random) {
        let source = self.pick(random, |model, file| model.index.contains_key(file));
        let free = self.pick(random, |model, file| {
            !model.index.contains_key(file) && !model.worktree.contains_key(file)
        });
        let file = FILES[random.below(FILES.len())];
        let content = random.below(CONTENTS.len());
        let operation = random.below(10);
        self.steps.push(format!(
            "move {operation}: {source} {free} {file} {content}"
        ));
        match operation {
            0..=3 => self.git_mv(source, free),
            4 | 5 => self.commit(),
            // Staged at once: a staged copy is what Git takes for the file.
            6 => {
                self.copy(source, free);
                self.stage(free);
            }
            7 => self.plain_mv(source, free),
            8 => self.stage(file),
            _ => self.write(file, content),
        }
    }

    /// A random file for which `wanted` holds, else the first.
    fn pick(&self, random: &mut Random, wanted: fn(&Model, &str) -> bool) -> &'static str {
        let fitting: Vec<_> = FILES
            .into_iter()
            .filter(|file| wanted(&self.model, file))
            .collect();
        match fitting.len() {
            0 => FILES[0],
            count => fitting[random.below(count)],
        }
    }

    fn copy(&mut self, from: &'static str, to: &'static str) {
        let worktree = &mut self.model.worktree;
        if let Some(content) = worktree.get(from).copied()
            && !worktree.contains_key(to)
        {
            worktree.insert(to, content);
            self.repo.write(to, CONTENTS[content].as_bytes());
        }
    }

    fn write(&mut self, file: &'static str, content: usize) {
        self.repo.write(file, CONTENTS[content].as_bytes());
        self.model.worktree.insert(file, content);
    }

    fn delete(&mut self, file: &'static str) {
        if self.model.worktree.remove(file).is_some() {
            fs::remove_file(self.repo.dir.join(file)).unwrap();
        }
    }

    fn stage(&mut self, file: &'static str) {
        if self.model.worktree.contains_key(file) || self.model.index.contains_key(file) {
            self.repo.git(&["add", "--all", "--", file]);
            copy_entry(&self.model.worktree, &mut self.model.index, file);
        }
    }

    fn commit(&mut self) {
        self.repo
            .git(&["commit", "--quiet", "--allow-empty", "--message", "step"]);
        self.model.head = self.model.index.clone();
    }

    fn git_mv(&mut self, from: &'static str, to: &'static str) {
        let model = &mut self.model;
        let movable = model.index.contains_key(from) && model.worktree.contains_key(from);
        if movable && !model.index.contains_key(to) && !model.worktree.contains_key(to) {
            fs::create_dir_all(self.repo.dir.join(to).parent().unwrap()).unwrap();
            self.repo.git(&["mv", from, to]);
            move_entry(&mut self.model.index, from, to);
            move_entry(&mut self.model.worktree, from, to);
        }
    }

    fn plain_mv(&mut self, from: &'static str, to: &'static str) {
        let worktree = &mut self.model.worktree;
        if worktree.contains_key(from) && !worktree.contains_key(to) {
            fs::create_dir_all(self.repo.dir.join(to).parent().unwrap()).unwrap();
            fs::rename(self.repo.dir.join(from), self.repo.dir.join(to)).unwrap();
            move_entry(worktree, from, to);
        }
    }

    fn restore_from_index(&mut self, file: &'static str) {
        if self.model.index.contains_key(file) {
            self.repo.git(&["checkout", "--quiet", "--", file]);
            copy_entry(&self.model.index, &mut self.model.worktree, file);
        }
    }

    fn restore_from_base(&mut self, file: &'static str) {
        if let Some(content) = self.model.base.get(file).copied() {
            self.write(file, content);
        }
    }

    fn unstage(&mut self, file: &'static str) {
        if self.model.index.contains_key(file) || self.model.head.contains_key(file) {
            self.repo.git(&["reset", "--quiet", "HEAD", "--", file]);
            copy_entry(&self.model.head, &mut self.model.index, file);
        }
    }

    fn remove_from_index(&mut self, file: &'static str) {
        if self.model.index.remove(file).is_some() {
            self.repo
                .git(&["rm", "--cached", "--quiet", "--force", "--", file]);
        }
    }

    /// Makes a timestamp stale. A new one each time: an edit that keeps the
    /// size and gets an earlier timestamp back is invisible to Git.
    fn touch(&mut self, file: &'static str) {
        if self.model.worktree.contains_key(file) {
            self.touches += 1;
            let stale = UNIX_EPOCH + Duration::from_secs(self.touches);
            let path = self.repo.dir.join(file);
            let file = fs::File::options().append(true).open(path).unwrap();
            file.set_modified(stale).unwrap();
        }
    }

    fn list(&self) -> Inventory {
        self.repo
            .list_with(&support::runner(&self.repo.dir), &self.base)
    }
}

fn copy_entry(from: &Files, to: &mut Files, file: &'static str) {
    match from.get(file) {
        Some(content) => to.insert(file, *content),
        None => to.remove(file),
    };
}

fn move_entry(files: &mut Files, from: &str, to: &'static str) {
    let content = files.remove(from).expect("the source was checked");
    files.insert(to, content);
}

/// Where a readable representation is and what it holds.
fn found(stage: &Stage) -> Option<(String, String)> {
    let file = stage.file()?;
    let path = file.path.portable().unwrap().as_str().to_owned();
    Some((path, file.content_id.as_str().to_owned()))
}

/// Base, `HEAD`, index and working tree.
fn representations(entry: &Entry) -> [Option<(String, String)>; 4] {
    let state = entry.state();
    let index = match state.index() {
        IndexState::Present { file } => Some(Stage::Present { file: file.clone() }),
        IndexState::Absent {} => None,
        other => panic!("unexpected index state {other:?}"),
    };
    [
        found(state.base()),
        found(state.head()),
        index.as_ref().and_then(found),
        found(state.worktree()),
    ]
}

/// Git's blob ID of each content.
fn content_ids() -> Vec<String> {
    let repo = Repo::new(&[]);
    CONTENTS
        .iter()
        .map(|content| {
            repo.write("content", content.as_bytes());
            repo.git(&["hash-object", "--no-filters", "content"])
        })
        .collect()
}

/// Old path to new path, as Git pairs them.
type Pairs = BTreeMap<String, String>;

const HEAD: usize = 1;
const WORKTREE: usize = 3;

/// The renames Git reports from the base to `HEAD`, the index and the working
/// tree. A pair whose old path is in the working tree is left out, as the
/// inventory sees no rename while something is still there.
fn git_renames(history: &History) -> [Pairs; 4] {
    let base = history.base.as_str();
    let comparisons: [&[&str]; 3] = [
        &["diff-tree", "-r", base, "HEAD"],
        &["diff-index", "--cached", base],
        &["diff-index", base],
    ];
    let [head, index, worktree] = comparisons.map(|comparison| {
        let options = ["-M50%", "--name-status"];
        let (command, rest) = comparison.split_at(1);
        let output = history.repo.git(&[command, &options, rest].concat());
        output
            .lines()
            .filter(|line| line.starts_with('R'))
            .map(|line| {
                let mut fields = line.split('\t').skip(1);
                let old = fields.next().unwrap().to_owned();
                (old, fields.next().unwrap().to_owned())
            })
            .filter(|(old, _)| !history.model.worktree.contains_key(old.as_str()))
            .collect()
    });
    [Pairs::new(), head, index, worktree]
}

/// Every version must be with the file Git's renames give it to. A name that one
/// representation gave a file stays with it while the content there does, or
/// while Git pairs that path with no other file.
fn check_grouping(history: &History, listed: &[[Option<(String, String)>; 4]], context: &str) {
    let pairs = git_renames(history);
    let in_model = [
        &history.model.base,
        &history.model.head,
        &history.model.index,
        &history.model.worktree,
    ];
    for versions in listed {
        let Some((old, _)) = &versions[0] else {
            let paths: BTreeSet<&String> = versions.iter().flatten().map(|(p, _)| p).collect();
            assert_eq!(
                paths.len(),
                1,
                "a new file under two names {paths:?}{context}"
            );
            continue;
        };
        for number in HEAD..=WORKTREE {
            let kept = versions[number - 1].as_ref().filter(|(path, id)| {
                let now = in_model[number].get(path.as_str());
                let unchanged = now.is_some_and(|c| history.ids[*c] == *id);
                let claimed = pairs[number]
                    .iter()
                    .any(|(other, new)| other != old && new == path);
                path != old && now.is_some() && (unchanged || !claimed)
            });
            let held = versions[number].as_ref();
            if let Some((earlier, _)) = kept {
                let holds = held.is_some_and(|(path, _)| path == earlier);
                assert!(
                    holds,
                    "{old} left {earlier} in representation {number}{context}"
                );
                continue;
            }
            let Some((path, _)) = held.filter(|(path, _)| path != old) else {
                continue;
            };
            let justified = pairs.iter().any(|set| set.get(old) == Some(path));
            assert!(justified, "{old} was never renamed to {path}{context}");
            let claimed = pairs[number]
                .iter()
                .any(|(other, new)| other != old && new == path);
            assert!(
                !claimed,
                "{old} holds another file's {path} in {number}{context}"
            );
        }
    }
}

fn check(history: &History, inventory: &Inventory) {
    let ids = &history.ids;
    let model = &history.model;
    let all = [&model.base, &model.head, &model.index, &model.worktree];
    let differing: BTreeSet<&str> = FILES
        .into_iter()
        .filter(|file| {
            all.iter()
                .any(|files| files.get(file) != model.base.get(file))
        })
        .collect();
    let context = format!(
        "\n{}\nbase {:?}\nhead {:?}\nindex {:?}\nworktree {:?}",
        history.steps.join("\n"),
        model.base,
        model.head,
        model.index,
        model.worktree
    );
    let listed: Vec<_> = inventory.entries.iter().map(representations).collect();
    check_grouping(history, &listed, &context);

    // Each version of a differing path appears once, and nothing else does.
    for (number, files) in all.iter().enumerate() {
        let mut actual: Vec<(String, String)> =
            listed.iter().filter_map(|r| r[number].clone()).collect();
        actual.sort();
        let expected: Vec<(String, String)> = differing
            .iter()
            .filter_map(|file| Some(((*file).to_owned(), ids[*files.get(file)?].clone())))
            .collect();
        assert_eq!(actual, expected, "representation {number}{context}");
    }
    for (entry, [base, _, _, worktree]) in inventory.entries.iter().zip(&listed) {
        let same = matches!(entry.net(), NetChange::Same(_));
        assert_eq!(same, base == worktree, "{}{context}", path(entry));
        // A path that differs between base and working tree is never "same".
        for (file, _) in base.iter().chain(worktree) {
            let differs = model.base.get(file.as_str()) != model.worktree.get(file.as_str());
            assert!(!(same && differs), "{file}{context}");
        }
        if let Some((from, _)) = entry.rename() {
            let from = from.portable().unwrap().as_str();
            assert!(!model.worktree.contains_key(from), "{from}{context}");
        }
    }
}

type Start = fn(&mut Random, &[String]) -> History;

fn run(histories: u64, steps: usize, start: Start, step: fn(&mut History, &mut Random)) {
    let ids = content_ids();
    for number in 0..histories {
        let mut random = Random(SEED.wrapping_add(number.wrapping_mul(0x9e37_79b9_7f4a_7c15)));
        let mut history = start(&mut random, &ids);
        for _ in 0..steps {
            step(&mut history, &mut random);
        }

        check(&history, &history.list());
    }
}

#[test]
fn random_histories_match_the_model() {
    run(HISTORIES, STEPS, History::new, History::step);
}

#[test]
fn random_moves_keep_each_files_versions_together() {
    let start = History::with_two_files;
    run(MOVE_HISTORIES, MOVE_STEPS, start, History::move_step);
}
