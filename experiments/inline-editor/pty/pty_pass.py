#!/usr/bin/env python3
"""Pseudo-terminal pass for the inline editor demo (DL-03).

Runs the real binary on a pty with scripted keys, compares the saved bytes with
hand-written expectations, and checks that the terminal is restored. This is not
a test of any particular terminal emulator, and it never touches the clipboard.

usage: pty_pass.py BINARY WORK_DIRECTORY   (from anywhere; exits 1 on failure)
"""
import fcntl, os, select, signal, struct, subprocess, sys, tempfile, termios, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIXTURE = (HERE.parent / "fixtures" / "ski_current.py").read_bytes()
CTRL_HOME, CTRL_END, HOME = b"\x1b[1;5H", b"\x1b[1;5F", b"\x1b[H"
DOWN, SHIFT_DOWN, F2 = b"\x1b[B", b"\x1b[1;2B", b"\x1bOQ"
SAVE, QUIT, COPY, PASTE, UNDO, REDO = b"\x13", b"\x11", b"\x03", b"\x16", b"\x1a", b"\x19"
# Sequences that must be in the output once the program has ended.
RESTORED = [b"\x1b[?1049l", b"\x1b[?1000l", b"\x1b[?2004l", b"\x1b[?25h"]
failures = []


def check(name, passed):
    print(f"{'PASS' if passed else 'FAIL'}  {name}")
    if not passed:
        failures.append(name)


class Session:
    def __init__(self, binary, work, arguments=(), size=(40, 140), controlling=True):
        self.tmp = Path(tempfile.mkdtemp(prefix="pty-", dir=work))
        self.master, self.slave = os.openpty()
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack("HHHH", *size, 0, 0))
        self.before = termios.tcgetattr(self.slave)
        self.output = b""
        self.process = subprocess.Popen(
            [binary, *arguments], stdin=self.slave, stdout=self.slave, stderr=self.slave,
            env={**os.environ, "TMPDIR": str(self.tmp), "TERM": "xterm-256color"},
            start_new_session=True,
            preexec_fn=(lambda: fcntl.ioctl(0, termios.TIOCSCTTY, 0)) if controlling else None)

    def drain(self, seconds=0.03):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if select.select([self.master], [], [], 0.01)[0]:
                self.output += os.read(self.master, 65536)

    def wait_for(self, predicate, seconds=5):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            self.drain()
            if predicate():
                return True
        return False

    def send(self, *keys):
        for key in keys:
            os.write(self.master, key)
            self.drain()

    def type(self, text):
        self.send(*(bytes([byte]) for byte in text))

    def saved(self):
        files = list(self.tmp.glob("inline-editor-*/ski_flow.py"))
        return files[0].read_bytes() if files else None

    def check_saved(self, name, expected):
        self.send(SAVE)
        check(name, self.wait_for(lambda: self.saved() == expected))

    def finish(self, name, status):
        ended = self.wait_for(lambda: self.process.poll() is not None)
        self.drain(0.2)
        if not ended:
            self.process.kill()
        check(f"{name}: exit status {status}", ended and self.process.returncode == status)
        check(f"{name}: termios restored", termios.tcgetattr(self.slave) == self.before)
        last_enter = self.output.rfind(b"\x1b[?1049h")
        check(f"{name}: screen, mouse, paste and cursor restored",
              all(self.output.rfind(sequence) > last_enter for sequence in RESTORED))
        os.close(self.master)
        os.close(self.slave)

    def started(self):
        check("started", self.wait_for(lambda: b"DOMAIN LENS" in self.output))
        return self

    def remove_kept_copy(self):
        for copy in self.tmp.glob("inline-editor-*/ski_flow.py"):
            copy.unlink()
            copy.parent.rmdir()
        self.tmp.rmdir()


def standard(binary, work):
    s = Session(binary, work, ["--keep"]).started()
    s.send(CTRL_HOME)
    s.type(b"# pty\r")
    s.send(CTRL_END, b"\x1b[200~x = 1\ry = 2\r\x1b[201~")
    edited = b"# pty\n" + FIXTURE + b"x = 1\ny = 2\n"
    s.check_saved("standard: typing and bracketed multi-line paste", edited)
    # Line 22 of the edited source is "def report"; deleted rows follow it.
    s.send(CTRL_HOME, *[DOWN] * 21, HOME, SHIFT_DOWN, COPY, CTRL_END, PASTE)
    copied = b"    def report(self, resort: str) -> WeatherReport:\n"
    s.check_saved("standard: copy across deleted rows, then paste", edited + copied)
    s.send(*[UNDO] * 8)
    s.check_saved("standard: undo to the exact original bytes", FIXTURE)
    s.send(*[REDO] * 8)
    s.check_saved("standard: redo", edited + copied)
    s.send(QUIT)
    s.finish("standard", 0)
    s.remove_kept_copy()


def mouse(binary, work):
    s = Session(binary, work, ["--keep"]).started()
    # SGR mouse: column 51, row 23 is the first deleted row at 140x40.
    s.send(b"\x1b[<0;51;23M", b"\x1b[<0;51;23m")
    s.type(b"!")
    marked = FIXTURE.replace(b"        name = resort", b"!        name = resort")
    s.check_saved("mouse: click on a deleted row, then type", marked)
    s.send(b"\x1b[<65;51;10M", b"\x1b[<64;51;10M", b"\x1b[5~", b"\x1b[6~", UNDO)
    s.check_saved("mouse: wheel, page keys and undo", FIXTURE)
    s.send(QUIT)
    s.finish("mouse", 0)
    s.remove_kept_copy()


def vim(binary, work):
    s = Session(binary, work, ["--vim", "--keep"], size=(24, 80)).started()
    check("vim: indicator shown", s.wait_for(lambda: b"VIM NORMAL" in s.output))
    s.type(b"dd")
    s.check_saved("vim: dd at 80x24", FIXTURE.split(b"\n", 1)[1])
    s.type(b"u")
    s.check_saved("vim: u", FIXTURE)
    s.send(F2, QUIT)
    s.finish("vim", 0)
    s.remove_kept_copy()


def leaving(binary, work):
    """Every way out restores the terminal and removes the copy."""
    for name, arguments, status in [("quit", [], 0), ("error", ["--fail-with-error"], 1),
                                    ("panic", ["--fail-with-panic"], 101), ("SIGTERM", [], 0)]:
        s = Session(binary, work, arguments)
        if name in ("quit", "SIGTERM"):
            s.started()
        if name == "quit":
            s.type(b"z")
            s.send(QUIT)
            check("quit: unsaved edits block the first Ctrl+Q",
                  not s.wait_for(lambda: s.process.poll() is not None, 0.5))
            s.send(QUIT)
        if name == "SIGTERM":
            s.process.send_signal(signal.SIGTERM)
        s.finish(name, status)
        check(f"{name}: disposable copy removed", not any(s.tmp.iterdir()))
        s.tmp.rmdir()


def hangup(binary, work):
    """The terminal disappears: the program must end and remove the copy.

    Closing the pty master is what a closed window does. With a controlling
    terminal the kernel also sends SIGHUP; without one nothing but the end of
    input tells the program, as when a parent shell does not forward it.
    """
    for name, controlling in [("closed terminal", True), ("closed, no SIGHUP", False),
                              ("SIGHUP alone", None)]:
        s = Session(binary, work, controlling=controlling is not False).started()
        if controlling is None:
            s.process.send_signal(signal.SIGHUP)
        else:
            os.close(s.master)
        ended = wait_for_exit(s.process, 5)
        check(f"{name}: the program ends", ended)
        if not ended:
            s.process.kill()
            s.process.wait()
        check(f"{name}: disposable copy removed", not any(s.tmp.iterdir()))
        if controlling is None:
            os.close(s.master)
        os.close(s.slave)
        remove_session_directory(s)


def stalled(binary, work):
    """The watcher ends a stuck program and still restores the terminal."""
    s = Session(binary, work, ["--stall"]).started()
    s.process.send_signal(signal.SIGTERM)
    s.finish("stalled", 1)
    check("stalled: disposable copy removed", not any(s.tmp.iterdir()))
    remove_session_directory(s)


def wait_for_exit(process, seconds):
    try:
        process.wait(seconds)
        return True
    except subprocess.TimeoutExpired:
        return False


def remove_session_directory(session):
    for copy in session.tmp.glob("inline-editor-*/ski_flow.py"):
        copy.unlink()
        copy.parent.rmdir()
    session.tmp.rmdir()


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    binary, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    work.mkdir(parents=True, exist_ok=True)
    for scenario in (standard, mouse, vim, leaving, hangup, stalled):
        scenario(str(binary), work)
    print(f"{len(failures)} failures")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
