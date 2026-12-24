#!/usr/bin/env python3
"""Unit and end-to-end tests for run_corpus.py using the fake rs7c in this directory.

Run:  python3 -m unittest -v /work/tools/tests/test_run_corpus.py
"""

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

import run_corpus as rc  # noqa: E402

FAKE = TESTS_DIR / "fake_rs7c.py"
FAKE_CMD = " ".join(shlex.quote(x) for x in (sys.executable, str(FAKE)))
BUILD_DIR = TOOLS_DIR / "build" / "test-tmp"


class Base(unittest.TestCase):
    def setUp(self):
        BUILD_DIR.mkdir(parents=True, exist_ok=True)
        self.tmp = Path(tempfile.mkdtemp(prefix="rc-", dir=BUILD_DIR))
        self.src = self.tmp / "src"
        self.src.mkdir()
        self.count_file = self.tmp / "compiles.txt"
        os.environ["FAKE_COUNT_FILE"] = str(self.count_file)

    def tearDown(self):
        os.environ.pop("FAKE_COUNT_FILE", None)
        shutil.rmtree(self.tmp, ignore_errors=True)

    def write(self, rel, body):
        path = self.src / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body, encoding="utf-8")
        return path

    def run_runner(self, *extra, rs7c=FAKE_CMD, paths=None, quiet=True):
        report = self.tmp / "report.json"
        argv = ["--corpus", "files", "--paths", *(paths or [str(self.src)]),
                "--rs7c", rs7c, "--workdir", str(self.tmp / "work"),
                "--report-json", str(report), "--report-md", str(self.tmp / "report.md"),
                "-j", "4"] + list(extra)
        if quiet:
            argv.append("-q")
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = rc.main(argv)
        data = json.loads(report.read_text(encoding="utf-8")) if report.exists() else None
        return code, data, buf.getvalue()

    def compile_count(self):
        if not self.count_file.exists():
            return 0
        return len(self.count_file.read_text(encoding="utf-8").splitlines())

    @staticmethod
    def statuses(data):
        return {r["id"]: r["status"] for r in data["results"]}


class DiscoveryTests(Base):
    def test_algorithms_count(self):
        if not rc.ALGORITHMS_ROOT.is_dir():
            self.skipTest("references not present")
        self.assertEqual(len(rc.discover("algorithms", [])), 1298)

    def test_official_count(self):
        if not rc.OFFICIAL_ROOT.is_dir():
            self.skipTest("references not present")
        self.assertEqual(len(rc.discover("official", [])), 129)

    def test_files_spaces_and_categories(self):
        self.write("a b/my prog (1).sd7", "x")
        self.write("top.sd7", "x")
        self.write("notes.txt", "x")
        jobs = rc.discover("files", [str(self.src)])
        ids = [j.id for j in jobs]
        self.assertEqual(ids, ["a b/my prog (1).sd7", "top.sd7"])
        self.assertEqual(jobs[0].category, "a b")
        self.assertEqual(jobs[1].category, self.src.name)

    def test_dedupe_and_single_file(self):
        p = self.write("one.sd7", "x")
        jobs = rc.discover("files", [str(p), str(self.src)])
        self.assertEqual(len(jobs), 1)

    def test_files_requires_paths(self):
        with self.assertRaises(rc.DiscoveryError):
            rc.discover("files", [])

    def test_missing_path_is_error(self):
        with self.assertRaises(rc.DiscoveryError):
            rc.discover("files", [str(self.tmp / "nope")])

    def test_select_filter_and_limit(self):
        for n in ("aa.sd7", "ab.sd7", "bb.sd7"):
            self.write(n, "x")
        jobs = rc.discover("files", [str(self.src)])
        self.assertEqual([j.id for j in rc.select_jobs(jobs, "a", 0)], ["aa.sd7", "ab.sd7"])
        self.assertEqual([j.id for j in rc.select_jobs(jobs, "", 2)], ["aa.sd7", "ab.sd7"])


class HelperTests(Base):
    def test_env_prepends_compiler_for_module_form(self):
        env = rc.make_env(["python3", "-m", "rs7c"])
        self.assertEqual(env["PYTHONPATH"].split(os.pathsep)[0], str(rc.COMPILER_DIR))
        env2 = rc.make_env(["python3", "-m", "rs7c"])  # idempotent
        self.assertEqual(env2["PYTHONPATH"].split(os.pathsep).count(str(rc.COMPILER_DIR)), 1)

    def test_env_untouched_for_path_form(self):
        before = os.environ.get("PYTHONPATH")
        env = rc.make_env(["/work/rs7c"])
        self.assertEqual(env.get("PYTHONPATH"), before)

    def test_preflight_missing_executable(self):
        msg = rc.preflight(["/nonexistent/dir/rs7c"], dict(os.environ))
        self.assertIn("not found", msg)

    def test_preflight_not_on_path(self):
        msg = rc.preflight(["rs7c-definitely-absent-xyz"], dict(os.environ))
        self.assertIn("not on PATH", msg)

    def test_preflight_unimportable_module(self):
        msg = rc.preflight([sys.executable, "-m", "rs7c_absent_module_xyz"], dict(os.environ))
        self.assertIn("not importable", msg)

    def test_preflight_ok_with_fake(self):
        self.assertIsNone(rc.preflight(shlex.split(FAKE_CMD), dict(os.environ)))

    def test_has_pass_line_crlf_and_prefix(self):
        p = self.tmp / "o.txt"
        p.write_bytes(b"hello\r\nPASS abc\r\n")
        self.assertTrue(rc.has_pass_line(p))
        p.write_bytes(b"  PASS abc\nPASSED\n")
        self.assertFalse(rc.has_pass_line(p))

    def test_read_tail_truncates_and_normalises(self):
        p = self.tmp / "t.txt"
        p.write_bytes(b"a" * 100 + b"\r\nend\r\n")
        tail = rc.read_tail(p, limit=20)
        self.assertTrue(tail.startswith("[... "))
        self.assertTrue(tail.endswith("end\n"))
        self.assertNotIn("\r", tail)

    def test_compile_message_prefers_error_line(self):
        tail = "warning: x\nfoo.sd7:3:5: error: bad token\nnote: y\n"
        self.assertEqual(rc.compile_message(tail), "foo.sd7:3:5: error: bad token")
        self.assertEqual(rc.compile_message(""), "no compiler output")


class EndToEndTests(Base):
    def test_status_matrix(self):
        self.write("ok.sd7", "PASS-marker-free program")
        self.write("crlf.sd7", "FAKE_CRLF")
        self.write("cfail.sd7", "FAKE_COMPILE_FAIL")
        self.write("noexe.sd7", "FAKE_COMPILE_NOEXE")
        self.write("rexit.sd7", "FAKE_RUN_EXIT=3")
        self.write("crash.sd7", "FAKE_RUN_CRASH")
        self.write("slow.sd7", "FAKE_RUN_SLEEP")
        self.write("nopass.sd7", "FAKE_NO_PASS")
        self.write("big.sd7", "FAKE_BIG=5")
        self.write("space name/with spaces.sd7", "ok")
        code, data, out = self.run_runner("--timeout", "2", "--pass-line", "yes")
        st = self.statuses(data)
        self.assertEqual(st["ok.sd7"], "pass")
        self.assertEqual(st["crlf.sd7"], "pass")
        self.assertEqual(st["big.sd7"], "pass")
        self.assertEqual(st["space name/with spaces.sd7"], "pass")
        self.assertEqual(st["cfail.sd7"], "compile_error")
        self.assertEqual(st["noexe.sd7"], "compile_error")
        self.assertEqual(st["rexit.sd7"], "runtime_error")
        self.assertEqual(st["crash.sd7"], "crash")
        self.assertEqual(st["slow.sd7"], "timeout")
        self.assertEqual(st["nopass.sd7"], "no_pass_line")
        self.assertEqual(code, 1)
        self.assertEqual(data["summary"]["passed"], 4)
        by_id = {r["id"]: r for r in data["results"]}
        self.assertIn("cfail.sd7:3:5", by_id["cfail.sd7"]["message"])
        self.assertIn("exit code 3", by_id["rexit.sd7"]["message"])
        self.assertIn("SIGKILL", by_id["crash.sd7"]["message"])
        self.assertTrue(by_id["big.sd7"]["stdout_tail"].startswith("[... "))
        self.assertIn("PASS big.sd7", by_id["big.sd7"]["stdout_tail"])
        md = (self.tmp / "report.md").read_text(encoding="utf-8")
        self.assertIn("### compile_error (2)", md)
        self.assertIn("| program | exit | message |", md)

    def test_compile_timeout(self):
        self.write("hang.sd7", "FAKE_COMPILE_SLEEP")
        code, data, _ = self.run_runner("--compile-timeout", "1")
        self.assertEqual(self.statuses(data)["hang.sd7"], "compile_timeout")

    def test_default_file_corpus_needs_no_pass_line(self):
        self.write("nopass.sd7", "FAKE_NO_PASS")
        code, data, _ = self.run_runner()
        self.assertEqual(self.statuses(data)["nopass.sd7"], "pass")
        self.assertEqual(code, 0)

    def test_cache_resume_and_rerun_failed(self):
        self.write("ok.sd7", "x")
        self.write("bad.sd7", "FAKE_RUN_EXIT=2")
        code, data, _ = self.run_runner()
        self.assertEqual(self.compile_count(), 2)
        self.assertEqual(data["summary"]["cached"], 0)

        code, data, _ = self.run_runner()
        self.assertEqual(self.compile_count(), 2, "second run must be fully cached")
        self.assertEqual(data["summary"]["cached"], 2)

        code, data, _ = self.run_runner("--rerun-failed")
        self.assertEqual(self.compile_count(), 3, "only the failed program is recompiled")
        self.assertEqual(data["summary"]["cached"], 1)

        code, data, _ = self.run_runner("--no-cache")
        self.assertEqual(self.compile_count(), 5)

    def test_cache_invalidated_by_source_change(self):
        p = self.write("ok.sd7", "x")
        self.run_runner()
        p.write_text("x changed and longer", encoding="utf-8")
        code, data, _ = self.run_runner()
        self.assertEqual(self.compile_count(), 2)
        self.assertEqual(data["summary"]["cached"], 0)

    def test_cli_missing_reports_clearly(self):
        self.write("a.sd7", "x")
        self.write("b.sd7", "x")
        code, data, out = self.run_runner(rs7c="/nonexistent/dir/rs7c")
        self.assertEqual(code, 2)
        self.assertEqual(set(self.statuses(data).values()), {"cli_missing"})
        self.assertEqual(data["summary"]["total"], 2)
        self.assertEqual(self.compile_count(), 0)

    def test_limit_and_filter_end_to_end(self):
        for n in ("a1.sd7", "a2.sd7", "b1.sd7"):
            self.write(n, "x")
        code, data, _ = self.run_runner("--filter", "a", "--limit", "1")
        self.assertEqual(sorted(self.statuses(data)), ["a1.sd7"])
        self.assertEqual(code, 0)

    def test_list_mode_does_not_run(self):
        self.write("a.sd7", "x")
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
            code = rc.main(["--corpus", "files", "--paths", str(self.src), "--list"])
        self.assertEqual(code, 0)
        self.assertEqual(buf.getvalue().strip(), "a.sd7")
        self.assertEqual(self.compile_count(), 0)


class CliArgumentTests(Base):
    def test_compile_argv_passes_includes(self):
        cfg = rc.Config(corpus="algorithms", rs7c=["x"], rs7c_text="x", includes=[Path("/lib")],
                        workdir=self.tmp, jobs=1, timeout=1, compile_timeout=1,
                        require_pass_line=True, rerun_failed=False, use_cache=True,
                        keep_exe=False, keep_logs=False, env={})
        job = rc.Job(id="a.sd7", path=Path("/src/a.sd7"), category="c")
        argv = rc.compile_argv(cfg, job, Path("/out/a"))
        self.assertEqual(argv[:2], ["x", "build"])
        self.assertIn("--cache-dir", argv)
        self.assertEqual(argv[argv.index("-I") + 1], "/lib")


class NetworkAndExtraArgTests(Base):
    def _write_network_tree(self):
        for rel in ("file_transfer/send_file.sd7", "file_transfer/receive_file.sd7",
                    "web_programming/crawl_google_results.sd7",
                    "web_programming/instagram_video.sd7", "ok.sd7"):
            self.write(rel, "x")

    def test_is_network_job_variants(self):
        cases = [
            (rc.Job(id="file_transfer/send_file.sd7", path=Path("/s/file_transfer/send_file.sd7"), category="file_transfer"), True),
            (rc.Job(id="web_programming/instagram_video.sd7", path=Path("/x/web_programming/instagram_video.sd7"), category="web_programming"), True),
            (rc.Job(id="send_file.sd7", path=Path("/s/file_transfer/send_file.sd7"), category="file_transfer"), True),
            (rc.Job(id="crawl_google_results.sd7", path=Path("/w/crawl_google_results.sd7"), category="web_programming"), True),
            (rc.Job(id="ok.sd7", path=Path("/s/ok.sd7"), category="s"), False),
            (rc.Job(id="web_programming/reddit.sd7", path=Path("/w/web_programming/reddit.sd7"), category="web_programming"), False),
        ]
        for job, expected in cases:
            self.assertEqual(rc.is_network_job(job), expected, job.id)
        self.assertEqual(len(rc.NETWORK_PROGRAMS), 4)

    def test_exclude_network_end_to_end(self):
        self._write_network_tree()
        code, data, _ = self.run_runner("--exclude-network")
        st = self.statuses(data)
        self.assertEqual(st["ok.sd7"], "pass")
        for rel in ("file_transfer/send_file.sd7", "file_transfer/receive_file.sd7",
                    "web_programming/crawl_google_results.sd7",
                    "web_programming/instagram_video.sd7"):
            self.assertEqual(st[rel], "skipped", rel)
        self.assertEqual(code, 0, "skipped programs must not fail the run")
        self.assertEqual(self.compile_count(), 1, "only ok.sd7 is compiled")
        s = data["summary"]
        self.assertEqual((s["skipped"], s["attempted"], s["failed"], s["pass_rate"]), (4, 1, 0, 100.0))
        self.assertEqual(s["by_category"]["file_transfer"]["skipped"], 2)
        md = (self.tmp / "report.md").read_text(encoding="utf-8")
        self.assertIn("## Skipped (network programs, --exclude-network)", md)
        self.assertIn("file_transfer/send_file.sd7", md)

    def test_network_programs_run_without_flag(self):
        self.write("file_transfer/send_file.sd7", "x")
        code, data, _ = self.run_runner()
        self.assertEqual(self.statuses(data)["file_transfer/send_file.sd7"], "pass")
        self.assertEqual(data["summary"]["skipped"], 0)
        self.assertEqual(self.compile_count(), 1)

    def test_extra_arg_compile_argv_and_end_to_end(self):
        cfg = rc.Config(corpus="files", rs7c=["x"], rs7c_text="x", includes=[],
                        workdir=self.tmp, jobs=1, timeout=1, compile_timeout=1,
                        require_pass_line=False, rerun_failed=False, use_cache=True,
                        keep_exe=False, keep_logs=False, env={}, extra_args=("--lenient", "--foo=bar"))
        job = rc.Job(id="a.sd7", path=Path("/src/a.sd7"), category="c")
        argv = rc.compile_argv(cfg, job, Path("/out/a"))
        self.assertEqual(argv[-2:], ["--lenient", "--foo=bar"])
        # End to end: the fake tolerates unknown args, so the run still passes.
        self.write("ok.sd7", "x")
        code, data, _ = self.run_runner("--extra-arg", "--lenient")
        self.assertEqual(code, 0)
        self.assertEqual(self.statuses(data)["ok.sd7"], "pass")
        self.assertEqual(data["config"]["extra_args"], ["--lenient"])


if __name__ == "__main__":
    unittest.main()
