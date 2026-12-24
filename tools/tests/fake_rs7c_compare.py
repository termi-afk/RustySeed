#!/usr/bin/env python3
"""Fake rs7c for compare_reference tests.

`build <src> -o <exe> ...` writes a small Python executable that prints the
exact contents of <src> (tests use plain-text sources whose content is the
expected stdout), so output matches fake_s7 by construction.  Markers:
  FAKE_COMPILE_FAIL   exit 1 with a file:line:col error
  FAKE_DIFF           executable prints "different output\\n" instead
  FAKE_RUN_SLEEP      executable sleeps forever
Unknown extra args (e.g. --extra-arg values forwarded by the tools) are
accepted and ignored.
"""
import argparse
import re
import stat
import sys
from pathlib import Path


def main(argv):
    if argv[:1] == ["--help"]:
        print("usage: fake_rs7c_compare {build,check} ...")
        return 0
    if not argv or argv[0] not in ("build", "check"):
        print("fake_rs7c_compare: unknown subcommand", file=sys.stderr)
        return 2
    ap = argparse.ArgumentParser(prog="fake_rs7c_compare " + argv[0])
    ap.add_argument("src")
    ap.add_argument("-o", dest="out", default=None)
    ap.add_argument("--cache-dir", default=None)
    ap.add_argument("-I", dest="incs", action="append", default=[])
    ns, _unknown = ap.parse_known_args(argv[1:])
    text = Path(ns.src).read_text(encoding="utf-8", errors="replace")
    if argv[0] == "check":
        print(f"ok: {ns.src}: 1 declarations, 1 functions, 0 included files")
        return 0
    if "FAKE_COMPILE_FAIL" in text:
        print(f"{ns.src}:1:1: error: fake compile error", file=sys.stderr)
        return 1
    if ns.out is None:
        print("fake_rs7c_compare: -o required", file=sys.stderr)
        return 2
    if "FAKE_DIFF" in text:
        output = "different output\n"
        body = f"sys.stdout.write({output!r})\n"
    elif "FAKE_RUN_SLEEP" in text:
        body = "import time; time.sleep(3600)\n"
    else:
        body = f"sys.stdout.write({text!r})\n"
    exe = Path(ns.out)
    exe.parent.mkdir(parents=True, exist_ok=True)
    exe.write_text(f"#!{sys.executable}\nimport sys\n{body}sys.stdout.flush()\n", encoding="utf-8")
    exe.chmod(exe.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
