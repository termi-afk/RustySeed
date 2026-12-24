#!/usr/bin/env python3
"""Negative tests for the rs7c CLI: invalid Seed7 programs must be rejected
with a nonzero exit code and a `file:line:col` diagnostic.

Each case below is a tiny Seed7 program written to a temporary directory and
fed to one CLI subcommand:

  * invalid cases must exit nonzero AND print `<name>.sd7:<line>:<col>`
    (in stdout or stderr), and
  * one valid control program must exit 0 (check mode only: in build mode a
    valid program additionally needs the Rust backend/rustc, so the control
    is reported as skipped there rather than failing for unrelated reasons).

Subcommand selection (`--mode`):
  auto   use `check` (parse only, fast) if `rs7c --help` lists it, else `build`;
         this is the default.
  check  invoke `rs7c check <src>` for every case.
  build  invoke `rs7c build <src> -o <exe>`; parse errors surface before rustc
         is ever reached, so the invalid cases still exercise diagnostics.

If the CLI is missing / not importable / lacks the requested subcommand,
every case is reported as `skipped` and the script exits 0 (use `--strict`
to make a missing CLI an exit-2 failure instead).  Exit codes: 0 = all
non-skipped cases behaved as expected, 1 = at least one case failed or
timed out, 2 = usage error / missing CLI under --strict.

Examples (inside the rustyseed-dev container):

  python3 /work/tools/check_negative.py
  python3 /work/tools/check_negative.py --mode build --report-json /work/tools/reports/check-negative.json
  python3 /work/tools/check_negative.py --rs7c "/work/rs7c" --filter bad --strict

`--extra-arg` is repeatable, each value is shlex-split and inserted after
the subcommand, e.g. `--extra-arg "-I /work/references/seed7/lib"`.
When `--rs7c` has the form `python3 -m rs7c`, PYTHONPATH is prepended with
/work/compiler (preserving any existing PYTHONPATH), mirroring run_corpus.py.
"""

from __future__ import annotations

import argparse
import concurrent.futures as futures
import dataclasses
import datetime as dt
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from collections import Counter
from pathlib import Path

TOOLS_DIR = Path(__file__).resolve().parent
COMPILER_DIR = Path("/work/compiler")
DEFAULT_REPORT_DIR = TOOLS_DIR / "reports"
TAIL_CHARS = 2000

PASS = "pass"
FAIL = "fail"
SKIPPED = "skipped"
TIMEOUT = "timeout"


@dataclasses.dataclass(frozen=True)
class Case:
    name: str
    source: str
    expect_error: bool = True
    note: str = ""


VALID = '$ include "seed7_05.s7i";\nconst proc: main is func begin writeln("hi"); end func;\n'

CASES = [
    Case("bad_expression",
         'const proc: main is func begin writeln( ; end func;\n',
         note="missing expression inside call"),
    Case("unclosed_paren",
         'const proc: main is func begin writeln("hi"; end func;\n',
         note="missing closing paren"),
    Case("stray_number",
         '12345\n',
         note="literal where a declaration is expected"),
    Case("garbage_declaration",
         'frobnicate the wibble;\n',
         note="unknown top-level token"),
    Case("unterminated_string",
         'const proc: main is func begin writeln("oops); end func;\n',
         note="newline inside string literal"),
    Case("missing_end_if",
         'const proc: main is func begin if TRUE then writeln("x"); end func;\n',
         note="if statement never closed with end if"),
    Case("bad_function_decl",
         'const func integer: is func begin end func;\n',
         note="missing function name"),
    Case("at_signs",
         '@@@\n',
         note="stray @ tokens"),
    Case("missing_include_semicolon",
         '$ include "seed7_05.s7i"\nconst proc: main is func begin writeln("hi") end func;\n',
         note="missing semicolon after include"),
    Case("unterminated_comment",
         '(* this never ends\nconst proc: main is func begin end func;\n',
         note="unterminated (* comment"),
    Case("bad_char_literal",
         "const proc: main is func begin writeln('ab'); end func;\n",
         note="multi-character char literal"),
    Case("missing_colon",
         'const proc main is func begin end func;\n',
         note="missing colon in proc declaration"),
    Case("valid_control", VALID, expect_error=False,
         note="well-formed program must be accepted (check mode)"),
]


@dataclasses.dataclass
class Result:
    name: str
    source: str
    expect_error: bool
    status: str
    note: str = ""
    exit_code: int | None = None
    location_found: bool = False
    seconds: float = 0.0
    message: str = ""
    stdout_tail: str = ""
    stderr_tail: str = ""


@dataclasses.dataclass
class Config:
    rs7c: list
    rs7c_text: str
    mode_requested: str
    mode: str | None
    workdir: Path
    timeout: float
    extra_args: tuple
    env: dict


def make_env(rs7c: list) -> dict:
    """Environment for the compiler; prepends /work/compiler for `-m rs7c`."""
    env = dict(os.environ)
    if "-m" in rs7c:
        idx = rs7c.index("-m")
        if idx + 1 < len(rs7c) and rs7c[idx + 1] == "rs7c":
            parts = [p for p in env.get("PYTHONPATH", "").split(os.pathsep) if p]
            if str(COMPILER_DIR) not in parts:
                parts.insert(0, str(COMPILER_DIR))
            env["PYTHONPATH"] = os.pathsep.join(parts)
    return env


def preflight(rs7c: list, env: dict, mode_requested: str, timeout: float = 30.0):
    """Return (problem_or_None, resolved_mode_or_None).

    resolved_mode is 'check' or 'build'; problem is a human-readable string
    when the CLI cannot be used at all.
    """
    if not rs7c:
        return "--rs7c is empty", None
    exe = rs7c[0]
    if os.path.dirname(exe):
        if not os.path.exists(exe):
            return f"rs7c executable not found: {exe}", None
    elif shutil.which(exe, path=env.get("PATH")) is None:
        return f"rs7c executable not on PATH: {exe}", None
    try:
        cp = subprocess.run(rs7c + ["--help"], env=env, capture_output=True,
                            text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return "`rs7c --help` timed out", None
    except OSError as exc:
        return f"cannot start rs7c: {exc}", None
    help_text = (cp.stdout or "") + (cp.stderr or "")
    for marker in ("No module named", "cannot be directly executed"):
        if marker in cp.stderr:
            first = next((ln.strip() for ln in cp.stderr.splitlines() if ln.strip()), "")
            return "rs7c not importable: " + first, None
    has_check = "check" in help_text
    has_build = "build" in help_text
    if mode_requested == "check":
        return (None, "check") if has_check else ("rs7c --help does not list a 'check' subcommand", None)
    if mode_requested == "build":
        return (None, "build") if has_build else ("rs7c --help does not list a 'build' subcommand", None)
    # auto
    if has_check:
        return None, "check"
    if has_build:
        return None, "build"
    return "rs7c --help lists neither a 'check' nor a 'build' subcommand", None


def location_search(output: str, filename: str):
    """Return the first `file:line:col` match for filename in output, or None."""
    return re.search(re.escape(filename) + r":\d+:\d+", output)


def tail(text: str, limit: int = TAIL_CHARS) -> str:
    text = (text or "").replace("\r\n", "\n").replace("\r", "\n")
    return text if len(text) <= limit else "[...truncated...]\n" + text[-limit:]


def run_case(case: Case, cfg: Config, problem: str | None) -> Result:
    src = cfg.workdir / "cases" / f"{case.name}.sd7"
    res = Result(name=case.name, source=str(src), expect_error=case.expect_error,
                 status=FAIL, note=case.note)
    if problem:
        res.status, res.message = SKIPPED, f"CLI unavailable: {problem}"
        return res
    if not case.expect_error and cfg.mode != "check":
        res.status = SKIPPED
        res.message = "valid control is only run in check mode (build would need the full backend)"
        return res
    argv = [*cfg.rs7c, cfg.mode, *cfg.extra_args]
    if cfg.mode == "build":
        exe = cfg.workdir / "bin" / case.name
        argv += [str(src), "-o", str(exe)]
    else:
        argv.append(str(src))
    t0 = time.monotonic()
    try:
        cp = subprocess.run(argv, cwd=str(cfg.workdir), env=cfg.env, stdin=subprocess.DEVNULL,
                            capture_output=True, text=True, timeout=cfg.timeout)
    except subprocess.TimeoutExpired as exc:
        res.seconds = round(time.monotonic() - t0, 3)
        res.status, res.message = TIMEOUT, f"exceeded {cfg.timeout:g}s"
        res.stdout_tail = tail(exc.stdout.decode(errors="replace") if isinstance(exc.stdout, bytes) else (exc.stdout or ""))
        res.stderr_tail = tail(exc.stderr.decode(errors="replace") if isinstance(exc.stderr, bytes) else (exc.stderr or ""))
        return res
    except OSError as exc:
        res.seconds = round(time.monotonic() - t0, 3)
        res.message = f"cannot start rs7c: {exc}"
        return res
    res.seconds = round(time.monotonic() - t0, 3)
    res.exit_code = cp.returncode
    res.stdout_tail = tail(cp.stdout)
    res.stderr_tail = tail(cp.stderr)
    combined = (cp.stdout or "") + (cp.stderr or "")
    loc = location_search(combined, src.name)
    res.location_found = loc is not None
    if case.expect_error:
        if cp.returncode == 0:
            res.message = "exit 0, expected a compile error"
        elif loc is None:
            res.message = f"exit {cp.returncode} but no file:line:col diagnostic in output"
        else:
            res.status, res.message = PASS, f"exit {cp.returncode}, diagnostic at {loc.group(0)}"
    else:
        if cp.returncode == 0:
            res.status, res.message = PASS, "accepted as expected"
        else:
            first = next((ln.strip() for ln in combined.splitlines() if ln.strip()), "")
            res.message = f"valid program rejected (exit {cp.returncode}): {first[:200]}"
    return res


def select_cases(substr: str):
    return [c for c in CASES if substr in c.name] if substr else list(CASES)


def build_report(cfg: Config, cases: list, results: list, problem: str | None,
                 mode_requested: str, command_text: str) -> dict:
    counts = Counter(r.status for r in results)
    return {
        "generated_at": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "command": command_text,
        "config": {"rs7c": cfg.rs7c_text, "mode_requested": mode_requested,
                   "mode": cfg.mode, "timeout": cfg.timeout,
                   "extra_args": list(cfg.extra_args), "workdir": str(cfg.workdir)},
        "cli_problem": problem,
        "summary": {"total": len(results), "pass": counts[PASS], "fail": counts[FAIL],
                    "timeout": counts[TIMEOUT], "skipped": counts[SKIPPED]},
        "cases": [dataclasses.asdict(r) for r in results],
    }


def render_markdown(report: dict) -> str:
    s = report["summary"]
    out = ["# rs7c negative tests (invalid Seed7 programs)", "",
           f"Generated: {report['generated_at']}  ",
           f"Command: `{report['command']}`  ",
           f"Mode: {report['config']['mode_requested']} -> {report['config']['mode'] or 'unavailable'}", ""]
    if report["cli_problem"]:
        out += [f"**CLI unavailable, all cases skipped:** {report['cli_problem']}", ""]
    out += [f"- Cases: **{s['total']}**, pass: **{s['pass']}**, fail: **{s['fail']}**, "
            f"timeout: **{s['timeout']}**, skipped: **{s['skipped']}", "",
            "| case | expect | status | exit | file:line:col | message |",
            "|---|---|---|---:|:---:|---|"]
    for r in report["cases"]:
        out.append(f"| {r['name']} | {'error' if r['expect_error'] else 'ok'} | {r['status']} | "
                   f"{'' if r['exit_code'] is None else r['exit_code']} | "
                   f"{'yes' if r['location_found'] else ''} | "
                   f"{' '.join(r['message'].split())[:200].replace('|', chr(92) + '|')} |")
    return "\n".join(out) + "\n"


def write_reports(report: dict, json_path, md_path) -> None:
    if json_path is not None:
        json_path.parent.mkdir(parents=True, exist_ok=True)
        json_path.write_text(json.dumps(report, indent=1), encoding="utf-8")
    if md_path is not None:
        md_path.parent.mkdir(parents=True, exist_ok=True)
        md_path.write_text(render_markdown(report), encoding="utf-8")


def _normalize_extra_arg_argv(argv):
    """Rewrite `--extra-arg VALUE` to `--extra-arg=VALUE`.

    Plain argparse refuses a value that looks like an option (`--lenient`,
    `-I /path`), which is exactly what --extra-arg is for; the `=` form is
    always accepted, so normalise to it (each value is shlex-split later).
    """
    if argv is None:
        argv = sys.argv[1:]
    argv = list(argv)
    out, i = [], 0
    while i < len(argv):
        if argv[i] == "--extra-arg" and i + 1 < len(argv):
            out.append("--extra-arg=" + argv[i + 1])
            i += 2
        else:
            out.append(argv[i])
            i += 1
    return out


def parse_args(argv=None):
    p = argparse.ArgumentParser(description="Negative tests: invalid Seed7 programs must fail with file:line:col.")
    p.add_argument("--rs7c", default="python3 -m rs7c", help='compiler command (default "python3 -m rs7c")')
    p.add_argument("--mode", choices=["auto", "check", "build"], default="auto",
                   help="subcommand to exercise (auto: check if listed, else build)")
    p.add_argument("--workdir", default=None,
                   help="directory for case sources/executables (default: a fresh temp dir, removed afterwards)")
    p.add_argument("--report-json", default=None, help="JSON report path (default reports/check-negative.json)")
    p.add_argument("--report-md", default=None, help="Markdown report path (default reports/check-negative.md)")
    p.add_argument("--no-report", action="store_true", help="do not write reports")
    p.add_argument("--timeout", type=float, default=30.0, help="timeout per CLI invocation, seconds")
    p.add_argument("-j", "--jobs", type=int, default=4, help="parallel workers (default 4)")
    p.add_argument("--filter", default="", help="only run cases whose name contains SUBSTR")
    p.add_argument("--extra-arg", dest="extra_args", action="append", default=[], metavar="ARG",
                   help="extra arg(s) after the subcommand, repeatable, shlex-split")
    p.add_argument("--strict", action="store_true",
                   help="exit 2 instead of 0 when the CLI is unavailable (cases skipped)")
    p.add_argument("-q", "--quiet", action="store_true", help="only print the final summary")
    return p.parse_args(_normalize_extra_arg_argv(argv))


def main(argv=None) -> int:
    args = parse_args(argv)
    cases = select_cases(args.filter)
    if not cases:
        print("check_negative: error: no cases selected", file=sys.stderr)
        return 2
    rs7c = shlex.split(args.rs7c)
    env = make_env(rs7c)
    problem, mode = preflight(rs7c, env, args.mode, timeout=max(args.timeout, 5.0))

    tmp_ctx = None
    if args.workdir:
        workdir = Path(args.workdir).absolute()
    else:
        tmp_ctx = tempfile.TemporaryDirectory(prefix="rs7c-negative-")
        workdir = Path(tmp_ctx.name)
    try:
        (workdir / "cases").mkdir(parents=True, exist_ok=True)
        (workdir / "bin").mkdir(parents=True, exist_ok=True)
        for case in cases:
            (workdir / "cases" / f"{case.name}.sd7").write_text(case.source, encoding="utf-8")
        extra_args = []
        for value in args.extra_args or []:
            extra_args.extend(shlex.split(value))
        cfg = Config(rs7c=rs7c, rs7c_text=args.rs7c, mode_requested=args.mode, mode=mode,
                     workdir=workdir, timeout=args.timeout, extra_args=tuple(extra_args), env=env)
        if problem:
            print(f"check_negative: CLI unavailable ({problem}); cases will be skipped", file=sys.stderr)
        results = []
        with futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
            futs = {pool.submit(run_case, case, cfg, problem): case for case in cases}
            for fut in futures.as_completed(futs):
                res = fut.result()
                results.append(res)
                if not args.quiet:
                    print(f"[{res.status:<8}] {res.name:<30} exit={res.exit_code} {res.message}", flush=True)
        order = {c.name: i for i, c in enumerate(cases)}
        results.sort(key=lambda r: order[r.name])
        command_text = " ".join(["check_negative.py"] + (argv or sys.argv[1:]))
        report = build_report(cfg, cases, results, problem, args.mode, command_text)
        if not args.no_report:
            json_path = Path(args.report_json) if args.report_json else DEFAULT_REPORT_DIR / "check-negative.json"
            md_path = Path(args.report_md) if args.report_md else DEFAULT_REPORT_DIR / "check-negative.md"
            write_reports(report, json_path.absolute(), md_path.absolute())
        s = report["summary"]
        print(f"check_negative ({args.mode} -> {mode or 'unavailable'}): {s['total']} cases, "
              f"{s['pass']} pass, {s['fail']} fail, {s['timeout']} timeout, {s['skipped']} skipped")
        if problem and args.strict:
            return 2
        if s["fail"] or s["timeout"]:
            return 1
        return 0
    finally:
        if tmp_ctx is not None:
            tmp_ctx.cleanup()


if __name__ == "__main__":
    sys.exit(main())
