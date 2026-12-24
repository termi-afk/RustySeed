#!/usr/bin/env python3
"""Fake reference Seed7 interpreter for compare_reference tests.

Prints the banner line `SEED7 INTERPRETER Version fake ...` followed by the
exact contents of the source file (the tests use plain-text .sd7 files whose
content *is* the expected stdout).  Markers in the source:
  FAKE_REF_EXIT=N   print banner, write to stderr, exit N
  FAKE_REF_SLEEP    sleep forever after the banner
"""
import re
import sys
import time
from pathlib import Path


def main(argv):
    if any(a in ("-h", "--help") for a in argv):
        print("SEED7 INTERPRETER Version fake")
        print("usage: fake_s7 [options] sourcefile")
        return 0
    args = [a for a in argv if not a.startswith("-")]
    if not args:
        print("fake_s7: no source", file=sys.stderr)
        return 2
    text = Path(args[-1]).read_text(encoding="utf-8", errors="replace")
    sys.stdout.write("SEED7 INTERPRETER Version fake  Copyright (c) fake\n")
    sys.stdout.flush()
    m = re.search(r"FAKE_REF_EXIT=(\d+)", text)
    if m:
        sys.stderr.write("fake reference failure\n")
        return int(m.group(1))
    if "FAKE_REF_SLEEP" in text:
        time.sleep(3600)
    sys.stdout.write(text)
    sys.stdout.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
