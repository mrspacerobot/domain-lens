"""The real binary on a pseudo-terminal, for pty_pass.py and measure.py."""
import fcntl, os, select, shutil, struct, subprocess, tempfile, termios, time
from pathlib import Path


class Session:
    def __init__(self, binary, work, arguments=(), size=(40, 140), controlling=True,
                 environment=None, cwd=None):
        self.tmp = Path(tempfile.mkdtemp(prefix="pty-", dir=work))
        self.master, self.slave = os.openpty()
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack("HHHH", *size, 0, 0))
        self.before = termios.tcgetattr(self.slave)
        self.output = b""
        variables = {**os.environ, "TMPDIR": str(self.tmp), "TERM": "xterm-256color",
                     **(environment or {})}
        take_terminal = (lambda: fcntl.ioctl(0, termios.TIOCSCTTY, 0)) if controlling else None
        self.process = subprocess.Popen(
            [binary, *arguments], stdin=self.slave, stdout=self.slave, stderr=self.slave,
            env=variables, cwd=cwd, start_new_session=True, preexec_fn=take_terminal)
        self.master_open = True

    def drain(self, seconds=0.03):
        end = time.monotonic() + seconds
        while self.master_open and time.monotonic() < end:
            if select.select([self.master], [], [], 0.005)[0]:
                try:
                    self.output += os.read(self.master, 65536)
                except OSError:
                    return

    def wait_for(self, predicate, seconds=10):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            self.drain()
            if predicate():
                return True
        return False

    def send_now(self, keys):
        os.write(self.master, keys)

    def send(self, *keys):
        for key in keys:
            os.write(self.master, key)
            self.drain(0.08)

    def type(self, text):
        self.send(*(bytes([byte]) for byte in text))

    def saved(self):
        files = list(self.tmp.glob("neovim-editor-*/source/*.py"))
        return files[0].read_bytes() if files else None

    def neovim(self):
        """The process ids of the Neovim started by the program."""
        children = subprocess.run(
            ["ps", "-o", "pid=", "--ppid", str(self.process.pid)],
            capture_output=True, text=True, check=False)
        return [int(pid) for pid in children.stdout.split()]

    def started(self):
        return self.wait_for(lambda: b"INSERT" in self.output or b"NORMAL" in self.output)

    def hang_up(self):
        os.close(self.master)
        self.master_open = False

    def close(self):
        if self.process.poll() is None:
            self.process.kill()
            self.process.wait()
        if self.master_open:
            self.hang_up()
        os.close(self.slave)
        shutil.rmtree(self.tmp, ignore_errors=True)
