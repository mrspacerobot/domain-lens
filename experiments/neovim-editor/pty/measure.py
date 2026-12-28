#!/usr/bin/env python3
"""Startup time, key press to drawn frame, and memory, on a pseudo-terminal at
140x40. The frame is timed to the bytes arriving here; a terminal emulator's own
drawing is not included.

usage: measure.py BINARY WORK_DIRECTORY   (use a release build)
"""
import statistics, sys, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from session import Session  # noqa: E402

SIZES = [500, 10_000, 50_000]
STARTS, KEYS = 5, 40
# One line in this many is deleted, and one in this many changed.
DELETED_EVERY, CHANGED_EVERY = 100, 97
MARK = "¤".encode()


def sources(lines):
    baseline = [f"def f{n}(x): return x + {n}" for n in range(lines)]
    current = [line + "  # changed" if n % CHANGED_EVERY == 0 else line
               for n, line in enumerate(baseline) if n % DELETED_EVERY != 1]
    return "\n".join(baseline) + "\n", "\n".join(current) + "\n"


def resident_mib(pid):
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmRSS"):
            return int(line.split()[1]) / 1024


def read_until(session, wanted, since, seconds=30):
    """The time at which `wanted` had arrived, read without fixed pauses."""
    end = time.monotonic() + seconds
    while wanted not in session.output[since:]:
        assert time.monotonic() < end, f"no {wanted!r}"
        session.drain(0.001)
    return time.monotonic()


def start(binary, work, arguments):
    begun = time.monotonic()
    session = Session(binary, work, arguments)
    return session, read_until(session, b"INSERT", 0) - begun


def measure(binary, work, lines):
    baseline, current = work / f"baseline-{lines}.py", work / f"current-{lines}.py"
    for path, text in zip((baseline, current), sources(lines)):
        path.write_text(text)
    arguments = ["--open", str(current), "--baseline", str(baseline)]
    starts = []
    for _ in range(STARTS):
        session, elapsed = start(binary, work, arguments)
        starts.append(elapsed)
        session.close()
    session, _ = start(binary, work, arguments)
    session.drain(1.0)
    presses = []
    for _ in range(KEYS):
        since, begun = len(session.output), time.monotonic()
        session.send_now(MARK)
        presses.append(read_until(session, MARK, since) - begun)
        session.drain(0.15)
    host = resident_mib(session.process.pid)
    neovim = resident_mib(session.neovim()[0])
    session.close()
    baseline.unlink()
    current.unlink()
    presses.sort()
    print(f"{lines:>6} lines: start {statistics.median(starts) * 1000:6.0f} ms  "
          f"key to frame median {statistics.median(presses) * 1000:6.1f} ms, "
          f"95th {presses[int(len(presses) * 0.95)] * 1000:6.1f} ms  "
          f"memory host {host:5.1f} MiB, Neovim {neovim:5.1f} MiB")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    binary, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    work.mkdir(parents=True, exist_ok=True)
    for lines in SIZES:
        measure(str(binary), work, lines)


if __name__ == "__main__":
    main()
