//! The reviewed repository is untrusted, and only the host writes the file.
//! Planted configuration in HOME, XDG, VIMINIT and PATH needs a real process
//! and is checked in pty/pty_pass.py.

mod common;

use std::path::{Path, PathBuf};

use common::{Harness, Scratch, Setup};

const TEXT: &str = "import evil\n";

/// A repository in which every file that could run something would leave
/// `ran` behind.
fn planted_repository() -> Scratch {
    let repository = Scratch::new();
    let root = &repository.0;
    let marker = root.join("ran");
    let lua = format!("io.open({marker:?}, 'w'):close()\n");
    let vimscript = format!("call writefile([], {marker:?})\n");
    for (name, contents) in [
        (".nvim.lua", &lua),
        (".nvimrc", &vimscript),
        (".exrc", &vimscript),
        ("plugin/evil.lua", &lua),
        ("after/plugin/evil.lua", &lua),
        ("ftplugin/python.lua", &lua),
        ("syntax/python.lua", &lua),
        ("indent/python.lua", &lua),
    ] {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, contents).expect("planted file");
    }
    let modeline = "# vim: set ft=vim foldmethod=expr foldexpr=execute('cq') :\n";
    std::fs::write(root.join("evil.py"), modeline).expect("modeline file");
    repository
}

fn files(directory: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(directory).expect("directory") {
        let path = entry.expect("entry").path();
        match path.is_dir() {
            true => found.extend(files(&path)),
            false => found.push(path),
        }
    }
    found.sort();
    found
}

/// The pane is back on the one reviewed file, unchanged.
fn assert_contained(h: &mut Harness, after: &str) {
    h.settle();
    let state = h.lua(
        "return ('%d %d %s'):format(#vim.api.nvim_list_wins(), #vim.api.nvim_list_bufs(), \
         vim.api.nvim_buf_get_name(0))",
    );
    assert_eq!(state.as_str(), Some("1 1 domainlens://file.py"), "{after}");
    assert_eq!(h.text(), TEXT, "{after}");
    assert_eq!(h.file(), TEXT.as_bytes(), "{after}");
}

#[test]
fn opening_files_of_a_planted_repository_runs_nothing() {
    let repository = planted_repository();
    let root = repository.0.display();
    let before = files(&repository.0);
    let mut h = Setup::vim(TEXT).start();
    for command in ["cd", "edit evil.py", "view .nvim.lua", "split evil.py"] {
        let command = match command {
            "cd" => format!(":cd {root}\n"),
            other => format!(":{other}\n"),
        };
        h.typed(&command);
        h.typed("\x1b");
        assert_contained(&mut h, &command);
    }
    assert_eq!(files(&repository.0), before);
}

#[test]
fn other_files_windows_and_buffers_give_way_to_the_reviewed_one() {
    let mut h = Setup::vim(TEXT).start();
    for command in [
        ":e /etc/hostname\n",
        ":enew\n",
        ":split\n",
        ":vsplit\n",
        ":new\n",
        ":tabnew\n",
        ":help\n",
        "gf",
        "gF",
        "gx",
        "K",
        "\x17f",
    ] {
        h.typed("gg$");
        h.typed(command);
        assert_contained(&mut h, command);
    }
}

#[test]
fn no_command_writes_anywhere_but_through_the_host() {
    let repository = planted_repository();
    let root = repository.0.display();
    let before = files(&repository.0);
    let mut h = Setup::vim(TEXT).start();
    for command in [
        "w {}/other",
        "w! {}/evil.py",
        "w >> {}/evil.py",
        "1w {}/part",
        "saveas {}/saved-as",
        "file {}/renamed",
        "wq {}/quit",
        "!touch {}/shell",
        "r !touch {}/read",
        "w !touch {}/piped",
        "terminal touch {}/terminal",
        "mkview {}/view/",
    ] {
        h.typed(&format!(":{}\n", command.replace("{}", &root.to_string())));
        h.typed("\x1b");
        if !command.starts_with("mkview") {
            assert_eq!(files(&repository.0), before, "{command}");
        }
    }
    assert_eq!(h.file(), TEXT.as_bytes());
    assert!(!h.app.quit);
}

#[test]
fn a_filter_runs_nothing_and_can_be_undone() {
    let mut h = Setup::vim("b\na\n").start();
    h.typed(":%!sort\n");
    h.typed("\x1b");
    h.typed("u");
    assert_eq!(h.text(), "b\na\n");
}

#[test]
fn reload_goes_back_to_the_last_save_without_reading_any_file() {
    let mut h = Setup::vim("one\n").start();
    h.typed("Atwo\x1b:w\n");
    h.typed("Athree\x1b:e!\n");
    assert_eq!(h.text(), "onetwo\n");
    assert!(h.shows("1 + onetwo"), "annotations follow the reload");
    h.typed("u");
    assert_eq!(h.text(), "onetwo\n", "loading is not an undo step");
    h.typed("Az\x1b");
    assert_eq!(h.text(), "onetwoz\n", "the host still hears changes");
}

#[test]
fn quitting_with_nothing_unsaved_quits() {
    for command in [":q\n", ":q!\n", ":qa\n", "ZQ", "ZZ"] {
        let mut h = Setup::vim(TEXT).start();
        send_without_waiting(&mut h, command);
        h.until(command, |h| h.app.quit);
    }
}

#[test]
fn quitting_that_would_lose_edits_keeps_them() {
    let mut h = Setup::vim("a\n").start();
    h.typed("Ab\x1b:q\n");
    assert!(!h.app.quit, ":q refuses an unsaved buffer");
    for command in [":q!\n", "ZQ", ":qa!\n", ":cq\n", ":bd!\n", ":bw!\n"] {
        let before = h.app.neovim_process_id();
        send_without_waiting(&mut h, command);
        h.until(command, |h| h.app.neovim_process_id() != before);
        h.settle();
        assert_eq!(h.text(), "ab\n", "{command}");
        assert!(h.shows("1 + ab"), "{command}: annotations are back");
        assert!(!h.app.quit && h.app.source.dirty(), "{command}");
        h.typed("\x1b");
    }
    assert_eq!(h.saved(), b"ab\n", "and they can still be saved");
}

fn send_without_waiting(h: &mut Harness, keys: &str) {
    use ratatui::crossterm::event::{Event, KeyCode};
    for character in keys.chars() {
        let code = match character {
            '\n' => KeyCode::Enter,
            other => KeyCode::Char(other),
        };
        h.app.on_terminal(Event::Key(code.into()));
    }
}

#[test]
fn editing_and_saving_leave_no_swap_undo_backup_or_shada_file() {
    let mut h = Setup::vim("a\n").start();
    h.typed("Ab\x1b:w\nAc\x1b:w\nqqAd\x1bq@q");
    let directory = h.fixture_directory().to_path_buf();
    let outside: Vec<PathBuf> = files(&directory)
        .into_iter()
        .filter(|path| !path.starts_with(directory.join("nvim-home")))
        .collect();
    assert_eq!(outside, [h.app.source.fixture.path()]);
    let left: Vec<String> = files(&directory.join("nvim-home"))
        .iter()
        .map(|path| path.display().to_string())
        .filter(|path| {
            [".sw", "shada", "undo", "backup", "~"]
                .iter()
                .any(|sign| path.contains(sign))
        })
        .collect();
    assert_eq!(left, [] as [String; 0]);
}

#[test]
fn nothing_outside_the_neovim_installation_is_on_the_runtime_path() {
    let mut h = Setup::vim(TEXT).start();
    let outside = h.lua(
        "local found = {} \
         for _, path in ipairs(vim.api.nvim_list_runtime_paths()) do \
           if not (vim.startswith(path, vim.env.VIMRUNTIME) or path:find('/lib/nvim$') \
             or vim.startswith(path, vim.env.HOME)) then found[#found + 1] = path end \
         end \
         return table.concat(found, ' ')",
    );
    assert_eq!(outside.as_str(), Some(""));
}

#[test]
fn closing_removes_everything_that_was_created() {
    let h = Setup::vim(TEXT).start();
    let scratch = h.scratch.0.clone();
    let common::Harness {
        app, scratch: kept, ..
    } = h;
    drop(app);
    assert_eq!(std::fs::read_dir(scratch).expect("scratch").count(), 0);
    drop(kept);
}
