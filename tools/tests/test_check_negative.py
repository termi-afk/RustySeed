#!/usr/bin/env python3
"""Tests for check_negative.py using fake_rs7c_check.py."""

import contextlib
import io
import json
import os
import shlex
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

TESTS_DIR = Path(__file__).resolve().parent
TOOLS_DIR = TESTS_DIR.parent
sys.path.insert(0, str(TOOLS_DIR))

import check_negative as cn  # noqa: E402

FAKE_CMD = " ".join(shlex.quote(x) for x in (sys.executable, str(TESTS_DIR / "fake_rs7c_check.py")))
BUILD_DIR = TOOLS_DIR / "build" / "test-tmp"


class CheckNegativeTests(unittest.TestCase):
    def setUp(self):
        BUILD_DIR.mkdir(parents=True, exist_ok=True)
        self.tmp = Path(tempfile.mkdtemp(prefix="cn-", dir=BUILD_DIR))

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_tool(self, *extra, rs7c=FAKE_CMD):
        report = self.tmp / "report.json"
        argv = ["--rs7c", rs7c, "--workdir", str(self.tmp / "work"),
                "--report-json", str(report), "--report-md", str(self.tmp / "report.md")] + list(extra)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
            code = cn.main(argv)
        data = json.loads(report.read_text(encoding="utf-8")) if report.exists() else None
        return code, data, buf.getvalue()

    def test_all_cases_pass_with_fake(self):
        code, data, _ = self.run_tool()
        self.assertEqual(code, 0)
        self.assertEqual(data["config"]["mode"], "check")
        self.assertEqual(data["summary"], {"total": 13, "pass": 13, "fail": 0, "timeout": 0, "skipped": 0})
        for case in data["cases"]:
            if case["expect_error"]:
                self.assertTrue(case["location_found"], case)
            else:
                self.assertEqual(case["exit_code"], 0)

    def test_filter(self):
        code, data, _ = self.run_tool("--filter", "bad_expression")
        self.assertEqual(code, 0)
        self.assertEqual([c["name"] for c in data["cases"]], ["bad_expression"])
        self.assertTrue(data["cases"][0]["location_found"])
        self.assertIn("bad_expression.sd7:", data["cases"][0]["message"])

    def test_cli_missing_skips_gracefully(self):
        code, data, _ = self.run_tool(rs7c="/nonexistent/dir/rs7c")
        self.assertEqual(code, 0)
        self.assertEqual(data["summary"]["skipped"], 13)
        self.assertIn("not found", data["cli_problem"])

    def test_cli_missing_strict_exit2(self):
        code, data, _ = self.run_tool("--strict", rs7c="/nonexistent/dir/rs7c")
        self.assertEqual(code, 2)
        self.assertEqual(data["summary"]["skipped"], 13)

    def test_build_mode_skips_valid_control(self):
        code, data, _ = self.run_tool("--mode", "build")
        self.assertEqual(code, 0)
        self.assertEqual(data["summary"]["pass"], 12)
        self.assertEqual(data["summary"]["skipped"], 1)
        valid = [c for c in data["cases"] if c["name"] == "valid_control"][0]
        self.assertEqual(valid["status"], "skipped")

    def test_cases_written_to_workdir(self):
        self.run_tool("--filter", "garbage")
        case_file = self.tmp / "work" / "cases" / "garbage_declaration.sd7"
        self.assertTrue(case_file.is_file())
        self.assertIn("frobnicate", case_file.read_text(encoding="utf-8"))

    def test_location_search(self):
        self.assertIsNotNone(cn.location_search("x/y.sd7:12:3: error: z", "y.sd7"))
        self.assertIsNone(cn.location_search("y.sd7:12 error", "y.sd7"))
        self.assertIsNone(cn.location_search("other.sd7:1:1", "y.sd7"))

    def test_no_cases_is_usage_error(self):
        buf = io.StringIO()
        with contextlib.redirect_stderr(buf):
            code = cn.main(["--filter", "no-such-case-xyz"])
        self.assertEqual(code, 2)


if __name__ == "__main__":
    unittest.main()
