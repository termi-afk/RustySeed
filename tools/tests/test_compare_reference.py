#!/usr/bin/env python3
"""Tests for compare_reference.py using fake_s7.py + fake_rs7c_compare.py.

Sources in these tests are plain-text files whose content *is* the expected
stdout: fake_s7 prints banner + content, the fake compiler builds an
executable that prints the content, so they match unless a FAKE_* marker
says otherwise.
"""

import contextlib
import io
import json
import shlex
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

TESTS_DIR = Path(__file__).resolve().parent
TOOLS_DIR = TESTS_DIR.parent
sys.path.insert(0, str(TOOLS_DIR))

import compare_reference as cr  # noqa: E402

FAKE_RS7C = " ".join(shlex.quote(x) for x in (sys.executable, str(TESTS_DIR / "fake_rs7c_compare.py")))
FAKE_S7 = " ".join(shlex.quote(x) for x in (sys.executable, str(TESTS_DIR / "fake_s7.py")))
BUILD_DIR = TOOLS_DIR / "build" / "test-tmp"


class HelperTests(unittest.TestCase):
    def test_strip_banner(self):
        data = b"SEED7 INTERPRETER Version 5.4.10  Copyright (c) x\nhello\n"
        self.assertEqual(cr.strip_banner(data), b"hello\n")
        self.assertEqual(cr.strip_banner(b"hello\n"), b"hello\n")
        self.assertEqual(cr.strip_banner(b"SEED7 INTERPRETER only line"), b"")

    def test_normalize(self):
        self.assertEqual(cr.normalize(b"a\r\nb\rc\n"), b"a\nb\nc\n")
        self.assertEqual(cr.normalize(b"a  \n\n", ignore_trailing_ws=True), b"a\n")
        self.assertEqual(cr.normalize(b"a  \n", ignore_trailing_ws=False), b"a  \n")

    def test_first_difference(self):
        d = cr.first_difference(b"a\nb\nc\n", b"a\nX\nc\n")
        self.assertEqual(d["line"], 2)
        self.assertEqual(d["expected"], "b")
        self.assertEqual(d["actual"], "X")
        d2 = cr.first_difference(b"a\n", b"a\nb\n")
        self.assertEqual((d2["line"], d2["expected"], d2["actual"]), (2, "", "b"))


class CompareTests(unittest.TestCase):
    def setUp(self):
        BUILD_DIR.mkdir(parents=True, exist_ok=True)
        self.tmp = Path(tempfile.mkdtemp(prefix="cr-", dir=BUILD_DIR))
        self.root = self.tmp / "prg"
        self.root.mkdir()

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def write(self, name, body):
        p = self.root / name
        p.write_text(body, encoding="utf-8")
        return p

    def run_tool(self, *extra, rs7c=FAKE_RS7C, reference=FAKE_S7):
        report = self.tmp / "report.json"
        argv = ["--official-root", str(self.root), "--rs7c", rs7c, "--reference", reference,
                "--workdir", str(self.tmp / "work"),
                "--report-json", str(report), "--report-md", str(self.tmp / "report.md")] + list(extra)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
            code = cr.main(argv)
        data = json.loads(report.read_text(encoding="utf-8")) if report.exists() else None
        return code, data, buf.getvalue()

    @staticmethod
    def statuses(data):
        return {r["id"]: r["status"] for r in data["results"]}

    def test_match_and_counts(self):
        self.write("hello.sd7", "hello world\n")
        self.write("fib.sd7", "fib(0) = 0\nfib(1) = 1\n")
        code, data, _ = self.run_tool("--programs", "hello", "fib")
        self.assertEqual(code, 0)
        self.assertEqual(self.statuses(data), {"hello.sd7": "pass", "fib.sd7": "pass"})
        self.assertEqual(data["summary"]["passed"], 2)
        hello = data["results"][0]
        self.assertEqual(hello["expected_sha256"], hello["actual_sha256"])
        self.assertEqual(hello["reference_exit_code"], 0)

    def test_mismatch_reports_first_diff(self):
        self.write("hello.sd7", "FAKE_DIFF\nhello world\n")
        code, data, _ = self.run_tool("--programs", "hello")
        self.assertEqual(code, 1)
        r = data["results"][0]
        self.assertEqual(r["status"], "mismatch")
        self.assertEqual(r["first_diff"]["line"], 1)
        self.assertIn("different output", r["first_diff"]["actual"])
        md = (self.tmp / "report.md").read_text(encoding="utf-8")
        self.assertIn("## First differences", md)

    def test_compile_error(self):
        self.write("hello.sd7", "FAKE_COMPILE_FAIL\n")
        code, data, _ = self.run_tool("--programs", "hello")
        self.assertEqual(code, 1)
        self.assertEqual(data["results"][0]["status"], "compile_error")
        self.assertIn("error", data["results"][0]["message"])

    def test_reference_error(self):
        self.write("hello.sd7", "FAKE_REF_EXIT=3\n")
        code, data, _ = self.run_tool("--programs", "hello")
        self.assertEqual(code, 1)
        r = data["results"][0]
        self.assertEqual(r["status"], "reference_error")
        self.assertEqual(r["reference_exit_code"], 3)

    def test_missing_source(self):
        code, data, _ = self.run_tool("--programs", "nosuchprog")
        self.assertEqual(code, 1)
        self.assertEqual(data["results"][0]["status"], "missing_source")

    def test_cli_missing_exit2(self):
        self.write("hello.sd7", "hello world\n")
        code, data, _ = self.run_tool("--programs", "hello", rs7c="/nonexistent/dir/rs7c")
        self.assertEqual(code, 2)
        self.assertEqual(self.statuses(data), {"hello.sd7": "cli_missing"})

    def test_reference_missing_exit2(self):
        self.write("hello.sd7", "hello world\n")
        code, data, _ = self.run_tool("--programs", "hello", reference="/nonexistent/dir/s7")
        self.assertEqual(code, 2)
        self.assertEqual(self.statuses(data), {"hello.sd7": "reference_missing"})

    def test_baseline_dir_mode_needs_no_s7(self):
        self.write("hello.sd7", "hello world\n")
        base = self.tmp / "baseline"
        base.mkdir()
        (base / "hello.out").write_text("hello world\n", encoding="utf-8")
        code, data, _ = self.run_tool("--programs", "hello", "--baseline-dir", str(base),
                                      reference="/nonexistent/dir/s7")
        self.assertEqual(code, 0)
        self.assertEqual(self.statuses(data), {"hello.sd7": "pass"})

    def test_list_mode(self):
        self.write("hello.sd7", "hello world\n")
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
            code = cr.main(["--official-root", str(self.root), "--programs", "hello", "--list"])
        self.assertEqual(code, 0)
        self.assertEqual(buf.getvalue().strip(), "hello.sd7")

    def test_caution_note_for_gcd(self):
        self.write("gcd.sd7", "gcd(1, 2)=1 okay\n")
        code, data, _ = self.run_tool("--programs", "gcd")
        self.assertEqual(data["results"][0]["status"], "pass")
        self.assertIn("RNG", data["results"][0]["note"])


if __name__ == "__main__":
    unittest.main()
