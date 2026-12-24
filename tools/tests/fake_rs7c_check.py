#!/usr/bin/env python3
"""Fake rs7c for check_negative tests.

A source is "valid" iff it is the well-formed control shape
($ include ...; ... writeln("hi"); end func;).  Anything else is rejected
with `<src>:<line>:<col>: error: fake ...` on stderr and exit 1, where
line:col is the position of the first recognised bad marker (or 1:1).
Supports the `check` and `build` subcommands; --help lists both.
Unknown extra args are accepted and ignored.
"""
import argparse
import stat
import sys
from pathlib import Path

INVALID_MARKERS = [
    "writeln( ;",
    'writeln("hi";',
    "frobnicate",
    '"oops',
    "if TRUE then",
    "const func integer: is",
    "@@@",
    'writeln("hi") end func;',
    "(* this never ends",
    "'ab'",
    "const proc main",
    "12345",
]


def is_valid(text):
    return ('$ include "seed7_05.s7i";' in text and 'writeln("hi");' in text
            and "writeln( ;" not in text)


def error_pos(text):
    best = None
    for marker in INVALID_MARKERS:
        idx = text.find(marker)
        if idx >= 0 and (best is None or idx < best):
            best = idx
    if best is None:
        return 1, 1
    line = text.count("\n", 0, best) + 1
    col = best - text.rfind("\n", 0, best)
    return line, col


def main(argv):
    if argv[:1] == ["--help"]:
        print("usage: fake_rs7c_check {build,check} ...")
        return 0
    if not argv or argv[0] not in ("build", "check"):
        print("fake_rs7c_check: unknown subcommand", file=sys.stderr)
        return 2
    ap = argparse.ArgumentParser(prog="fake_rs7c_check " + argv[0])
    ap.add_argument("src")
    ap.add_argument("-o", dest="out", default=None)
    ap.add_argument("--cache-dir", default=None)
    ap.add_argument("-I", dest="incs", action="append", default=[])
    ns, _unknown = ap.parse_known_args(argv[1:])
    text = Path(ns.src).read_text(encoding="utf-8", errors="replace")
    if not is_valid(text):
        line, col = error_pos(text)
        print(f"{ns.src}:{line}:{col}: error: fake syntax error", file=sys.stderr)
        return 1
    if argv[0] == "build" and ns.out:
        exe = Path(ns.out)
        exe.parent.mkdir(parents=True, exist_ok=True)
        exe.write_text(f"#!{sys.executable}\nprint('hi')\n", encoding="utf-8")
        exe.chmod(exe.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    print(f"ok: {ns.src}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
