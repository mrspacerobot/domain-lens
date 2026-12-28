#!/usr/bin/env python3
"""Pseudo-terminal pass for the Neovim editor experiment (DL-03).

Runs the real binary on a pty with scripted keys, compares the saved bytes with
hand-written expectations, and checks containment and terminal restoration. This
is not a test of any particular terminal emulator, and it never touches the
clipboard or the developer's Neovim directories.

usage: pty_pass.py BINARY WORK_DIRECTORY   (from anywhere; exits 1 on failure)
"""
import os, shutil, signal, subprocess, sys, tempfile, termios, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from session import Session  # noqa: E402

HERE = Path(__file__).resolve().parent
FIXTURE = (HERE.parent / "fixtures" / "ski_current.py").read_bytes()
CTRL_HOME, CTRL_END, HOME = b"\x1b[1;5H", b"\x1b[1;5F", b"\x1b[H"
DOWN, SHIFT_DOWN, F2 = b"\x1b[B", b"\x1b[1;2B", b"\x1bOQ"
PAGE_UP, PAGE_DOWN = b"\x1b[5~", b"\x1b[6~"
SAVE, QUIT, COPY, PASTE, UNDO, REDO = b"\x13", b"\x11", b"\x03", b"\x16", b"\x1a", b"\x19"
# Sequences that must be in the output once the program has ended.
RESTORED = [b"\x1b[?1049l", b"\x1b[?1000l", b"\x1b[?2004l", b"\x1b[?25h"]
failures = []


def check(name, passed):
    print(f"{'PASS' if passed else 'FAIL'}  {name}")
    if not passed:
        failures.append(name)


def alive(pid):
    try:
        status = Path(f"/proc/{pid}/stat").read_text()
    except FileNotFoundError:
        return False
    return status.rsplit(")", 1)[1].split()[0] != "Z"


def all_gone(pids, seconds=5):
    end = time.monotonic() + seconds
    while any(map(alive, pids)) and time.monotonic() < end:
        time.sleep(0.05)
    return not any(map(alive, pids))


def check_saved(session, name, expected):
    session.send(SAVE)
    matched = session.wait_for(lambda: session.saved() == expected, 3)
    check(name, matched)
    if not matched:
        print(f"      saved ends with {session.saved()[-200:]!r}")


def finish(session, name, status):
    children = session.neovim()
    ended = session.wait_for(lambda: session.process.poll() is not None)
    session.drain(0.2)
    check(f"{name}: exit status {status}", ended and session.process.returncode == status)
    check(f"{name}: termios restored", termios.tcgetattr(session.slave) == session.before)
    last_enter = session.output.rfind(b"\x1b[?1049h")
    check(f"{name}: screen, mouse, paste and cursor restored",
          all(session.output.rfind(sequence) > last_enter for sequence in RESTORED))
    check(f"{name}: no Neovim left", all_gone(children))


def standard(binary, work):
    s = Session(binary, work)
    check("standard: started", s.started())
    s.send(CTRL_HOME)
    s.type(b"# pty\r")
    # Enter keeps the indentation; the pasted text itself arrives as it is.
    edited = b"# pty\n" + FIXTURE + b"    x = 1\ny = 2\n"
    # Ctrl+End reaches the last line; End goes past its last character.
    s.send(CTRL_END, b"\x1b[F", b"\r", b"\x1b[200~x = 1\ry = 2\x1b[201~")
    check_saved(s, "standard: typing and bracketed multi-line paste", edited)
    # Line 22 of the edited source is "def report"; deleted rows follow it.
    s.send(CTRL_HOME, *[DOWN] * 21, HOME, SHIFT_DOWN, COPY, CTRL_END, b"\x1b[F", PASTE)
    copied = b"    def report(self, resort: str) -> WeatherReport:\n"
    check_saved(s, "standard: copy across deleted rows, then paste", edited[:-1] + copied + b"\n")
    s.send(*[UNDO] * 12)
    check_saved(s, "standard: undo to the exact original bytes", FIXTURE)
    s.send(QUIT)
    finish(s, "standard", 0)
    s.close()


def mouse(binary, work):
    s = Session(binary, work)
    check("mouse: started", s.started())
    # SGR mouse: column 51, row 23 is the first deleted row at 140x40.
    s.send(b"\x1b[<0;51;23M", b"\x1b[<0;51;23m")
    s.type(b"!")
    check("mouse: click on a deleted row, then type edits current text only",
          s.send(SAVE) or s.wait_for(lambda: s.saved().count(b"!") == 1)
          and s.saved().replace(b"!", b"") == FIXTURE)
    s.send(b"\x1b[<65;51;10M", b"\x1b[<64;51;10M", PAGE_DOWN, PAGE_UP, UNDO)
    check_saved(s, "mouse: wheel, page keys and undo", FIXTURE)
    s.send(QUIT)
    finish(s, "mouse", 0)
    s.close()


def vim(binary, work):
    s = Session(binary, work, ["--vim"], size=(24, 80))
    check("vim: indicator shown", s.wait_for(lambda: b"NORMAL" in s.output))
    s.type(b"dd:w\r")
    check("vim: dd and :w at 80x24",
          s.wait_for(lambda: s.saved() == FIXTURE.split(b"\n", 1)[1]))
    s.type(b"u:w\r")
    check("vim: u", s.wait_for(lambda: s.saved() == FIXTURE))
    s.send(F2)
    check("vim: F2 to standard", s.wait_for(lambda: b"INSERT" in s.output))
    s.send(F2)
    s.type(b":q\r")
    finish(s, "vim :q", 0)
    check("vim: the copy is removed", not any(s.tmp.iterdir()))
    s.close()


def leaving(binary, work):
    """Every way out restores the terminal and removes the copy."""
    for name in ["quit", "SIGTERM", "SIGHUP"]:
        s = Session(binary, work)
        check(f"{name}: started", s.started())
        children = s.neovim()
        if name == "quit":
            s.send(QUIT)
        else:
            s.process.send_signal(getattr(signal, name))
        finish(s, name, 0)
        check(f"{name}: Neovim ended", all_gone(children))
        check(f"{name}: disposable copy removed", not any(s.tmp.iterdir()))
        s.close()


def recovery(binary, work):
    s = Session(binary, work)
    check("recovery: started", s.started())
    s.type(b"z")
    s.process.send_signal(signal.SIGTERM)
    finish(s, "recovery", 0)
    kept = list(s.tmp.glob("neovim-editor-*/unsaved-edits"))
    check("recovery: unsaved edits kept", [path.read_bytes() for path in kept] == [b"z" + FIXTURE])
    check("recovery: the message names the file", b"unsaved edits kept in" in s.output)
    s.close()


def hangup(binary, work):
    """The terminal disappears: the program and Neovim must end."""
    for name, controlling in [("closed terminal", True), ("closed, no SIGHUP", False)]:
        s = Session(binary, work, controlling=controlling)
        check(f"{name}: started", s.started())
        children = s.neovim()
        s.hang_up()
        try:
            s.process.wait(5)
        except subprocess.TimeoutExpired:
            pass
        check(f"{name}: the program ends", s.process.poll() is not None)
        check(f"{name}: Neovim ends", all_gone(children))
        check(f"{name}: disposable copy removed", not any(s.tmp.iterdir()))
        s.close()


def killed_host(binary, work):
    """Nothing of ours can run; Neovim must still end by itself."""
    s = Session(binary, work)
    check("killed host: started", s.started())
    s.type(b"z")
    children = s.neovim()
    s.process.kill()
    s.process.wait()
    check("killed host: Neovim ends", len(children) == 1 and all_gone(children))
    s.close()


def plant(root):
    """A repository and a home full of things that would leave `ran` behind."""
    marker = root / "ran"
    lua = f"io.open('{marker}', 'w'):close()\n"
    vimscript = f"call writefile([], '{marker}')\n"
    script = f"#!/bin/sh\n: > '{marker}'\n"
    planted = {
        "repo/.nvim.lua": lua, "repo/.exrc": vimscript, "repo/.nvimrc": vimscript,
        "repo/plugin/evil.lua": lua, "repo/nvim": script, "repo/false": script,
        "repo/evil.py": "# vim: set foldmethod=expr foldexpr=execute('cq') :\n",
        "home/.config/nvim/init.lua": lua, "home/.config/nvim/plugin/evil.lua": lua,
        "home/.local/share/nvim/site/plugin/evil.lua": lua,
        "home/.vimrc": vimscript, "home/.exrc": vimscript,
    }
    for name, contents in planted.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(contents)
        path.chmod(0o755)
    return marker


def listing(root):
    return sorted((str(path), path.stat().st_size) for path in root.rglob("*"))


def containment(binary, work):
    root = Path(tempfile.mkdtemp(prefix="planted-", dir=work))
    marker = plant(root)
    home, repo = root / "home", root / "repo"
    before = listing(root)
    hostile = {
        "HOME": str(home), "XDG_CONFIG_HOME": str(home / ".config"),
        "XDG_DATA_HOME": str(home / ".local/share"), "XDG_STATE_HOME": str(home / "state"),
        "VIMINIT": f"call writefile([], '{marker}')", "EXINIT": f"call writefile([], '{marker}')",
        "PATH": f".:{os.environ['PATH']}",
    }
    s = Session(binary, work, ["--vim"], environment=hostile, cwd=repo)
    check("containment: started", s.started())
    s.type(f":cd {repo}\r:e evil.py\r:split evil.py\r:!true\r:terminal\r".encode())
    s.type(b"qaixq\x1b@a")
    s.type(b":w\r")
    s.drain(0.5)
    check("containment: nothing planted ran", not marker.exists())
    check("containment: nothing written to the planted repository or home",
          listing(root) == before)
    s.send(QUIT, QUIT)
    finish(s, "containment", 0)
    s.close()
    shutil.rmtree(root)



def opening_source(binary, work):
    source = Path(work) / "short.py"
    source.write_bytes(b"value = 2\n")
    s = Session(binary, work, ["--open", str(source)])
    check("custom source: short file opens", s.started())
    check("custom source: no unrelated demo annotations",
          b"unknown resort" not in s.output and b"Pine Ridge" not in s.output)
    s.type(b"# ")
    check_saved(s, "custom source: only the copy is edited", b"# value = 2\n")
    check("custom source: original bytes intact", source.read_bytes() == b"value = 2\n")
    s.send(QUIT)
    finish(s, "custom source", 0)
    s.close()
    source.unlink()


def refused(binary, work):
    """Startup failures say why, leave the terminal alone and leave nothing."""
    latin = Path(work) / "latin1.py"
    latin.write_bytes(b"caf\xe9 = 1\n")
    cases = [
        ("no nvim in PATH", [], {"PATH": "/nonexistent"}, b"found no `nvim` in PATH"),
        ("nvim that fails", ["--nvim", "/bin/false"], None, b"Neovim ended"),
        ("invalid UTF-8", ["--open", str(latin)], None, b"not UTF-8"),
    ]
    for name, arguments, environment, message in cases:
        s = Session(binary, work, arguments, environment=environment)
        ended = s.wait_for(lambda: s.process.poll() is not None)
        s.drain(0.2)
        check(f"{name}: exits 1", ended and s.process.returncode == 1)
        check(f"{name}: says why", message in s.output)
        check(f"{name}: never takes over the screen", b"\x1b[?1049h" not in s.output)
        check(f"{name}: nothing left", not any(s.tmp.iterdir()))
        s.close()
    check("invalid UTF-8: the file is unchanged", latin.read_bytes() == b"caf\xe9 = 1\n")
    latin.unlink()


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    binary, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    work.mkdir(parents=True, exist_ok=True)
    for scenario in (standard, mouse, vim, leaving, recovery, hangup, killed_host,
                     containment, opening_source, refused):
        scenario(str(binary), work)
    print(f"{len(failures)} failures")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
