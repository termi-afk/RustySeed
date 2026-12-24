#!/usr/bin/env python3
"""Fake rs7c used to test run_corpus.py without the real compiler.

Behaviour is selected by markers in the Seed7 source text:

  FAKE_COMPILE_FAIL       rs7c prints a file:line:col error and exits 1
  FAKE_COMPILE_SLEEP      rs7c sleeps forever (compile timeout)
  FAKE_COMPILE_NOEXE      rs7c exits 0 without writing the executable
  FAKE_RUN_EXIT=N         executable exits with status N (and prints to stderr)
  FAKE_RUN_SLEEP          executable sleeps forever (run timeout)
  FAKE_RUN_CRASH          executable kills itself with SIGKILL
  FAKE_NO_PASS            executable exits 0 without a PASS line
  FAKE_CRLF               PASS line is terminated with CRLF
  FAKE_BIG=MB             executable prints MB megabytes before its PASS line
  (no marker)             executable prints "PASS <basename>" and exits 0

Every compile invocation appends a line to $FAKE_COUNT_FILE when that variable is set,
so tests can check caching.
"""

import argparse
import os
import re
import stat
import sys
import time
from pathlib import Path


def compile_main(argv):
    if argv[:1] == ["--help"]:
        print("usage: fake_rs7c {build} ...")
        return 0
    if not argv or argv[0] != "build":
        print("fake_rs7c: unknown subcommand", file=sys.stderr)
        return 2
    ap = argparse.ArgumentParser(prog="fake_rs7c build")
    ap.add_argument("src")
    ap.add_argument("-o", dest="out", required=True)
    ap.add_argument("--cache-dir", default=None)
    ap.add_argument("-I", dest="incs", action="append", default=[])
    ns, _unknown = ap.parse_known_args(argv[1:])  # tolerate --extra-arg values forwarded by run_corpus

    count_file = os.environ.get("FAKE_COUNT_FILE")
    if count_file:
        with open(count_file, "a", encoding="utf-8") as fh:
            fh.write(ns.src + "\n")

    text = Path(ns.src).read_text(encoding="utf-8", errors="replace")
    if "FAKE_COMPILE_FAIL" in text:
        print(f"{ns.src}:3:5: error: fake syntax error", file=sys.stderr)
        print("1 error(s) found", file=sys.stderr)
        return 1
    if "FAKE_COMPILE_SLEEP" in text:
        time.sleep(3600)
    if "FAKE_COMPILE_NOEXE" in text:
        return 0
    exe = Path(ns.out)
    exe.parent.mkdir(parents=True, exist_ok=True)
    exe.write_text(
        f"#!{sys.executable}\n"
        "import sys\n"
        f"sys.path.insert(0, {str(Path(__file__).resolve().parent)!r})\n"
        "import fake_rs7c\n"
        f"fake_rs7c.run_program({os.path.abspath(ns.src)!r})\n",
        encoding="utf-8",
    )
    exe.chmod(exe.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return 0


def run_program(src):
    """Body of the generated executable; mirrors the markers of the source."""
    text = Path(src).read_text(encoding="utf-8", errors="replace")
    name = os.path.basename(src)
    m = re.search(r"FAKE_RUN_EXIT=(\d+)", text)
    if m:
        sys.stderr.write(f"fake failure in {name}\n")
        sys.stderr.flush()
        sys.exit(int(m.group(1)))
    if "FAKE_RUN_SLEEP" in text:
        time.sleep(3600)
    if "FAKE_RUN_CRASH" in text:
        import signal
        os.kill(os.getpid(), signal.SIGKILL)
    if "FAKE_NO_PASS" in text:
        sys.stdout.write("hello\n")
        sys.exit(0)
    m = re.search(r"FAKE_BIG=(\d+)", text)
    if m:
        chunk = ("x" * 1023 + "\n").encode()
        out = sys.stdout.buffer
        for _ in range(int(m.group(1)) * 1024):
            out.write(chunk)
        out.flush()
    eol = "\r\n" if "FAKE_CRLF" in text else "\n"
    sys.stdout.buffer.write(f"PASS {name}{eol}".encode())
    sys.stdout.flush()
    sys.exit(0)


if __name__ == "__main__":
    sys.exit(compile_main(sys.argv[1:]))
