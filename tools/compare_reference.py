#!/usr/bin/env python3
"""Compare rs7c-compiled output against the reference Seed7 interpreter.

For each selected official example (`references/seed7/prg/*.sd7`) this tool

  1. builds `<src>` with rs7c (`rs7c build <src> -o <exe> --cache-dir ...`),
  2. runs that executable (stdin /dev/null, cwd = source dir, timeout),
  3. obtains expected stdout, either by running the reference interpreter
     (`/tmp/seed7ref/bin/s7 <src>`, the default) or by reading a stored
     baseline `<stem>.out` from `--baseline-dir` (e.g. /work/reports/ref_official),
  4. strips the interpreter banner -- the first stdout line, when it starts
     with `SEED7 INTERPRETER` -- normalises CRLF to LF from both sides, and
     compares the remaining stdout bytes exactly.

Only stdout is compared.  Exit codes, stderr tails, timings, hashes and the
first differing line are recorded in the JSON report so a mismatch is
debuggable without rerunning anything.

Default program set (verified fast + deterministic with the reference
interpreter, stdin from /dev/null):

    hello fib celsius hanoi roman printpi1 printpi2 printpi3

Deliberately NOT in the default set (select them explicitly if you want them;
a warning note is attached to their results):

    gcd        output depends on the RNG seed -- differs between runs
    tak        prints wall-clock timestamps and a measured duration
    spigotpi   very slow in the interpreter (>20 s, still printing at timeout)
    prime      polls the real keyboard (fails with stdin /dev/null)
    clock,pairs,echo ... interactive / stdin-driven examples

Usage (inside the rustyseed-dev container):

  python3 /work/tools/compare_reference.py
  python3 /work/tools/compare_reference.py --programs hello fib roman
  python3 /work/tools/compare_reference.py --baseline-dir /work/reports/ref_official --programs hello fib
  python3 /work/tools/compare_reference.py --rs7c "/work/rs7c" --timeout 60 -j 8
  python3 /work/tools/compare_reference.py --list

Exit codes: 0 = every selected program matched, 1 = at least one
mismatch/compile/reference/timeout failure, 2 = usage error or the compiler
or reference interpreter is unavailable (reported per program as
cli_missing / reference_missing).

When `--rs7c` is `python3 -m rs7c`, PYTHONPATH is prepended with
/work/compiler (preserving any existing PYTHONPATH), as in run_corpus.py.
`--extra-arg` (repeatable, shlex-split) is appended to each `rs7c build`.
"""

from __future__ import annotations

import argparse
import concurrent.futures as futures
import dataclasses
import datetime as dt
import hashlib
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import threading
import time
from collections import Counter, defaultdict
from pathlib import Path

TOOLS_DIR = Path(__file__).resolve().parent
COMPILER_DIR = Path("/work/compiler")
OFFICIAL_ROOT = Path("/work/references/seed7/prg")
DEFAULT_WORKDIR = TOOLS_DIR / "build" / "compare-reference"
DEFAULT_REPORT_DIR = TOOLS_DIR / "reports"
DEFAULT_REFERENCE = "/tmp/seed7ref/bin/s7"
BANNER_PREFIX = b"SEED7 INTERPRETER"
TAIL_BYTES = 4000

PASS = "pass"
MISMATCH = "mismatch"
COMPILE_ERROR = "compile_error"
COMPILE_TIMEOUT = "compile_timeout"
REFERENCE_ERROR = "reference_error"
REFERENCE_MISSING = "reference_missing"
CLI_MISSING = "cli_missing"
TIMEOUT = "timeout"
MISSING_SOURCE = "missing_source"
INTERNAL_ERROR = "internal_error"
STATUSES = (PASS, MISMATCH, COMPILE_ERROR, COMPILE_TIMEOUT, REFERENCE_ERROR,
            REFERENCE_MISSING, CLI_MISSING, TIMEOUT, MISSING_SOURCE, INTERNAL_ERROR)

DEFAULT_PROGRAMS = ["hello", "fib", "celsius", "hanoi", "roman",
                    "printpi1", "printpi2", "printpi3"]

KNOWN_CAUTIONS = {
    "gcd": "output depends on RNG seed; exact comparison will usually mismatch",
    "tak": "prints wall-clock timestamps and measured durations",
    "spigotpi": "very slow in the reference interpreter",
    "prime": "polls the real keyboard; fails with stdin /dev/null",
    "clock": "interactive clock; prints current time",
    "pairs": "interactive/stdin-driven example",
    "echo": "stdin-driven example (empty with stdin /dev/null)",
    "fannkuch": "compute-heavy; timed out in the stored baseline run",
}


@dataclasses.dataclass(frozen=True)
class Job:
    id: str
    path: Path | None
    token: str


@dataclasses.dataclass
class Result:
    id: str
    path: str
    status: str
    note: str = ""
    message: str = ""
    exit_code: int | None = None
    reference_exit_code: int | None = None
    compile_seconds: float = 0.0
    run_seconds: float = 0.0
    reference_seconds: float = 0.0
    expected_sha256: str = ""
    actual_sha256: str = ""
    expected_bytes: int = 0
    actual_bytes: int = 0
    first_diff: dict | None = None
    compile_tail: str = ""
    stdout_tail: str = ""
    stderr_tail: str = ""
    reference_stdout_tail: str = ""
    reference_stderr_tail: str = ""


@dataclasses.dataclass
class Config:
    rs7c: list
    rs7c_text: str
    reference: list
    reference_text: str
    baseline_dir: Path | None
    includes: list
    extra_args: tuple
    workdir: Path
    timeout: float
    compile_timeout: float
    jobs: int
    ignore_trailing_ws: bool
    keep_exe: bool
    env: dict
    problem: str | None = None
    problem_status: str = CLI_MISSING


# ------------------------------------------------------------------ helpers

def make_env(rs7c: list) -> dict:
    env = dict(os.environ)
    if "-m" in rs7c:
        idx = rs7c.index("-m")
        if idx + 1 < len(rs7c) and rs7c[idx + 1] == "rs7c":
            parts = [p for p in env.get("PYTHONPATH", "").split(os.pathsep) if p]
            if str(COMPILER_DIR) not in parts:
                parts.insert(0, str(COMPILER_DIR))
            env["PYTHONPATH"] = os.pathsep.join(parts)
    return env


def command_problem(argv: list, env: dict, what: str):
    """None if argv[0] exists / is on PATH, else a human-readable problem."""
    if not argv:
        return f"{what} command is empty"
    exe = argv[0]
    if os.path.dirname(exe):
        if not os.path.exists(exe):
            return f"{what} executable not found: {exe}"
    elif shutil.which(exe, path=env.get("PATH")) is None:
        return f"{what} executable not on PATH: {exe}"
    return None


def preflight(cfg: Config):
    """Return (problem, status) -- problem None means both tools are usable."""
    problem = command_problem(cfg.rs7c, cfg.env, "rs7c")
    if problem:
        return problem, CLI_MISSING
    try:
        cp = subprocess.run(cfg.rs7c + ["--help"], env=cfg.env, capture_output=True,
                            text=True, timeout=30)
    except subprocess.TimeoutExpired:
        return "`rs7c --help` timed out", CLI_MISSING
    except OSError as exc:
        return f"cannot start rs7c: {exc}", CLI_MISSING
    for marker in ("No module named", "cannot be directly executed"):
        if marker in (cp.stderr or ""):
            first = next((ln.strip() for ln in cp.stderr.splitlines() if ln.strip()), "")
            return "rs7c not importable: " + first, CLI_MISSING
    if cfg.baseline_dir is not None:
        if not cfg.baseline_dir.is_dir():
            return f"baseline directory not found: {cfg.baseline_dir}", REFERENCE_MISSING
        return None, ""
    problem = command_problem(cfg.reference, cfg.env, "reference interpreter")
    if problem:
        return problem, REFERENCE_MISSING
    return None, ""


def strip_banner(data: bytes) -> bytes:
    """Drop the first line if it is the Seed7 interpreter banner."""
    if data.startswith(BANNER_PREFIX):
        nl = data.find(b"\n")
        return data[nl + 1:] if nl >= 0 else b""
    return data


def normalize(data: bytes, ignore_trailing_ws: bool = False) -> bytes:
    data = data.replace(b"\r\n", b"\n").replace(b"\r", b"\n")
    if ignore_trailing_ws:
        lines = [ln.rstrip(b" \t") for ln in data.split(b"\n")]
        while lines and lines[-1] == b"":
            lines.pop()
        data = b"\n".join(lines) + (b"\n" if lines else b"")
    return data


def first_difference(expected: bytes, actual: bytes):
    exp_lines = expected.decode("utf-8", errors="replace").splitlines()
    act_lines = actual.decode("utf-8", errors="replace").splitlines()
    for i in range(max(len(exp_lines), len(act_lines))):
        e = exp_lines[i] if i < len(exp_lines) else None
        a = act_lines[i] if i < len(act_lines) else None
        if e != a:
            clip = lambda x: "" if x is None else (x if len(x) <= 300 else x[:297] + "...")
            return {"line": i + 1, "expected": clip(e), "actual": clip(a)}
    # Byte difference with identical lines (e.g. final newline only).
    return {"line": len(exp_lines) + 1, "expected": "<bytes differ after last line>",
            "actual": "<bytes differ after last line>"}


def clip_lines(text: str, limit: int = 300) -> str:
    for ln in text.splitlines():
        if ln.strip():
            return " ".join(ln.split())[:limit]
    return ""


def read_tail(path: Path, limit: int = TAIL_BYTES) -> str:
    try:
        size = path.stat().st_size
    except OSError:
        return ""
    with path.open("rb") as fh:
        truncated = size > limit
        if truncated:
            fh.seek(size - limit)
        data = fh.read()
    text = data.decode("utf-8", errors="replace").replace("\r\n", "\n").replace("\r", "\n")
    return (f"[... {size - limit} bytes omitted ...]\n" + text) if truncated else text


def bytes_tail(data: bytes, limit: int = TAIL_BYTES) -> str:
    text = data.decode("utf-8", errors="replace").replace("\r\n", "\n").replace("\r", "\n")
    return text if len(text) <= limit else f"[... {len(text) - limit} chars omitted ...]\n" + text[-limit:]


_LIVE = set()
_LIVE_LOCK = threading.Lock()


def _kill(proc) -> None:
    try:
        if os.name == "posix":
            os.killpg(proc.pid, signal.SIGKILL)
        else:
            proc.kill()
    except OSError:
        pass


def spawn(argv: list, *, cwd: Path, env: dict, timeout: float, out, err):
    proc = subprocess.Popen(argv, cwd=str(cwd), env=env, stdin=subprocess.DEVNULL,
                            stdout=out, stderr=err, start_new_session=(os.name == "posix"))
    with _LIVE_LOCK:
        _LIVE.add(proc)
    try:
        try:
            return proc.wait(timeout=timeout), False
        except subprocess.TimeoutExpired:
            _kill(proc)
            proc.wait()
            return proc.returncode, True
    finally:
        with _LIVE_LOCK:
            _LIVE.discard(proc)


def resolve_program(token: str, official_root: Path):
    """Resolve a stem / filename / path token to a Job (path may be None)."""
    cand = Path(token)
    path = None
    if cand.is_file():
        path = cand
    elif (official_root / token).is_file():
        path = official_root / token
    elif not token.endswith(".sd7") and (official_root / (token + ".sd7")).is_file():
        path = official_root / (token + ".sd7")
    if path is None:
        return Job(id=token, path=None, token=token)
    try:
        jid = path.resolve().relative_to(official_root.resolve()).as_posix()
    except ValueError:
        jid = path.name
    return Job(id=jid, path=path, token=token)


def slug(job: Job) -> str:
    safe = re.sub(r"[^A-Za-z0-9_.-]+", "_", job.id).strip("_")[:120]
    digest = hashlib.sha1((str(job.path) if job.path else job.token).encode()).hexdigest()[:8]
    return f"{safe}-{digest}"


def compile_argv(cfg: Config, job: Job, exe: Path) -> list:
    argv = [*cfg.rs7c, "build", str(job.path), "-o", str(exe),
            "--cache-dir", str(cfg.workdir / "cache")]
    for inc in cfg.includes:
        argv += ["-I", str(inc)]
    argv += [str(a) for a in cfg.extra_args]
    return argv


# ------------------------------------------------------------------- runner

def run_one(job: Job, cfg: Config) -> Result:
    note = KNOWN_CAUTIONS.get(Path(job.id).stem, "")
    res = Result(id=job.id, path=str(job.path) if job.path else "", status=INTERNAL_ERROR, note=note)
    if job.path is None:
        res.status, res.message = MISSING_SOURCE, f"source not found for {job.token!r}"
        return res
    if cfg.problem:
        res.status, res.message = cfg.problem_status, cfg.problem
        return res
    logs = cfg.workdir / "logs"
    exe = cfg.workdir / "bin" / slug(job)
    clog = logs / f"{slug(job)}.compile.log"
    olog = logs / f"{slug(job)}.stdout"
    elog = logs / f"{slug(job)}.stderr"
    rlog_out = logs / f"{slug(job)}.reference.stdout"
    rlog_err = logs / f"{slug(job)}.reference.stderr"
    try:
        exe.unlink(missing_ok=True)
        t0 = time.monotonic()
        with clog.open("wb") as fh:
            rc, timed_out = spawn(compile_argv(cfg, job, exe), cwd=job.path.parent,
                                  env=cfg.env, timeout=cfg.compile_timeout, out=fh, err=fh)
        res.compile_seconds = round(time.monotonic() - t0, 3)
        res.compile_tail = read_tail(clog)
        if timed_out:
            res.status, res.message = COMPILE_TIMEOUT, f"rs7c exceeded {cfg.compile_timeout:g}s"
            return res
        if rc != 0:
            res.status, res.exit_code = COMPILE_ERROR, rc
            err_line = next((ln.strip() for ln in res.compile_tail.splitlines()
                             if "error" in ln.lower()), "")
            res.message = f"rs7c exit {rc}: {err_line or clip_lines(res.compile_tail)}"
            return res
        if not exe.is_file():
            res.status, res.message = COMPILE_ERROR, "rs7c exited 0 but produced no executable"
            return res

        # --- expected stdout -------------------------------------------------
        if cfg.baseline_dir is not None:
            baseline = cfg.baseline_dir / (job.path.stem + ".out")
            if not baseline.is_file():
                res.status = REFERENCE_MISSING
                res.message = f"no baseline file {baseline} (run without --baseline-dir to use s7)"
                return res
            expected_raw = baseline.read_bytes()
            res.reference_seconds = 0.0
        else:
            t1 = time.monotonic()
            with rlog_out.open("wb") as out, rlog_err.open("wb") as err:
                rc, timed_out = spawn([*cfg.reference, str(job.path)], cwd=job.path.parent,
                                      env=cfg.env, timeout=cfg.timeout, out=out, err=err)
            res.reference_seconds = round(time.monotonic() - t1, 3)
            res.reference_exit_code = rc
            res.reference_stdout_tail = read_tail(rlog_out)
            res.reference_stderr_tail = read_tail(rlog_err)
            if timed_out:
                res.status, res.message = TIMEOUT, f"reference interpreter exceeded {cfg.timeout:g}s"
                return res
            if rc != 0:
                res.status = REFERENCE_ERROR
                res.message = f"reference exit {rc}: {clip_lines(res.reference_stderr_tail) or clip_lines(res.reference_stdout_tail)}"
                return res
            expected_raw = rlog_out.read_bytes() if rlog_out.exists() else b""

        # --- our executable --------------------------------------------------
        t2 = time.monotonic()
        with olog.open("wb") as out, elog.open("wb") as err:
            rc, timed_out = spawn([str(exe)], cwd=job.path.parent, env=cfg.env,
                                  timeout=cfg.timeout, out=out, err=err)
        res.run_seconds = round(time.monotonic() - t2, 3)
        res.exit_code = rc
        res.stdout_tail = read_tail(olog)
        res.stderr_tail = read_tail(elog)
        if timed_out:
            res.status, res.message = TIMEOUT, f"compiled program exceeded {cfg.timeout:g}s"
            return res
        if rc != 0:
            res.status = MISMATCH
            try:
                sig = signal.Signals(-rc).name if rc < 0 else ""
            except ValueError:
                sig = ""
            res.message = f"compiled program exit {rc} {sig}: {clip_lines(res.stderr_tail)}".strip()
            return res

        expected = normalize(strip_banner(expected_raw), cfg.ignore_trailing_ws)
        actual_raw = olog.read_bytes() if olog.exists() else b""
        actual = normalize(actual_raw, cfg.ignore_trailing_ws)
        res.expected_sha256 = hashlib.sha256(expected).hexdigest()
        res.actual_sha256 = hashlib.sha256(actual).hexdigest()
        res.expected_bytes, res.actual_bytes = len(expected), len(actual)
        if cfg.baseline_dir is not None:
            res.reference_stdout_tail = bytes_tail(expected_raw)
        if expected == actual:
            res.status, res.message = PASS, "stdout matches reference (banner stripped, CRLF normalised)"
        else:
            res.status = MISMATCH
            res.first_diff = first_difference(expected, actual)
            d = res.first_diff
            res.message = (f"stdout differs at line {d['line']}: "
                           f"expected {d['expected'][:120]!r} != actual {d['actual'][:120]!r}")
        return res
    except OSError as exc:
        res.status, res.message = INTERNAL_ERROR, f"runner OS error: {exc}"
        return res
    except Exception as exc:  # noqa: BLE001 - a worker must never take the batch down
        res.status, res.message = INTERNAL_ERROR, f"runner exception: {exc!r}"
        return res
    finally:
        if not cfg.keep_exe:
            exe.unlink(missing_ok=True)


# ---------------------------------------------------------------- reporting

def build_summary(results: list, cfg: Config, command_text: str, interrupted: bool = False) -> dict:
    counts = Counter(r.status for r in results)
    return {
        "generated_at": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "command": command_text,
        "reference": cfg.reference_text if cfg.baseline_dir is None else f"baseline-dir {cfg.baseline_dir}",
        "config": {"rs7c": cfg.rs7c_text, "includes": [str(p) for p in cfg.includes],
                   "extra_args": list(cfg.extra_args), "timeout": cfg.timeout,
                   "compile_timeout": cfg.compile_timeout, "jobs": cfg.jobs,
                   "ignore_trailing_ws": cfg.ignore_trailing_ws, "workdir": str(cfg.workdir)},
        "cli_problem": cfg.problem,
        "interrupted": interrupted,
        "summary": {"total": len(results), "passed": counts[PASS],
                    "failed": len(results) - counts[PASS],
                    "counts": {s: counts[s] for s in STATUSES if counts[s]}},
        "results": [dataclasses.asdict(r) for r in results],
    }


def md_cell(text: str, limit: int = 200) -> str:
    return " ".join(str(text).split())[:limit].replace("|", "\\|")


def render_markdown(report: dict) -> str:
    s = report["summary"]
    out = ["# rs7c vs reference Seed7 interpreter (official examples)", "",
           f"Generated: {report['generated_at']}  ",
           f"Command: `{report['command']}`  ",
           f"Reference: `{report['reference']}`", "",
           f"- Selected: **{s['total']}**, matched: **{s['passed']}**, "
           f"not matched: **{s['failed']}**" + (", **INTERRUPTED**" if report["interrupted"] else ""), ""]
    if report["cli_problem"]:
        out += [f"**Tool unavailable:** {report['cli_problem']}", ""]
    out += ["## Results", "", "| program | status | exit | ref exit | message |",
            "|---|---|---:|---:|---|"]
    for r in report["results"]:
        out.append(f"| {md_cell(r['id'], 80)} | {r['status']} | "
                   f"{'' if r['exit_code'] is None else r['exit_code']} | "
                   f"{'' if r['reference_exit_code'] is None else r['reference_exit_code']} | "
                   f"{md_cell(r['message'])} |")
    bad = [r for r in report["results"] if r["first_diff"]]
    if bad:
        out += ["", "## First differences", ""]
        for r in bad:
            d = r["first_diff"]
            out += [f"### {r['id']} (line {d['line']})", "",
                    f"- expected: `{md_cell(d['expected'], 300)}`",
                    f"- actual:   `{md_cell(d['actual'], 300)}`", ""]
    return "\n".join(out) + "\n"


def write_reports(report: dict, json_path, md_path) -> None:
    if json_path is not None:
        json_path.parent.mkdir(parents=True, exist_ok=True)
        json_path.write_text(json.dumps(report, indent=1), encoding="utf-8")
    if md_path is not None:
        md_path.parent.mkdir(parents=True, exist_ok=True)
        md_path.write_text(render_markdown(report), encoding="utf-8")


# ---------------------------------------------------------------------- CLI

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
    p = argparse.ArgumentParser(
        description="Compare rs7c output with the reference Seed7 interpreter (banner stripped).")
    p.add_argument("--programs", nargs="*", default=None,
                   help="official example stems/names/paths (default: hello fib celsius hanoi "
                        "roman printpi1 printpi2 printpi3)")
    p.add_argument("--official-root", default=str(OFFICIAL_ROOT), help="directory holding prg/*.sd7")
    p.add_argument("--reference", default=DEFAULT_REFERENCE,
                   help='reference interpreter command (default "/tmp/seed7ref/bin/s7"; '
                        'ignored with --baseline-dir)')
    p.add_argument("--baseline-dir", default=None,
                   help="compare against stored <stem>.out files here instead of running s7, "
                        "e.g. /work/reports/ref_official")
    p.add_argument("--rs7c", default="python3 -m rs7c", help='compiler command (default "python3 -m rs7c")')
    p.add_argument("-I", "--include", dest="includes", action="append", default=[], metavar="DIR",
                   help="extra -I directory for rs7c build (repeatable)")
    p.add_argument("--extra-arg", dest="extra_args", action="append", default=[], metavar="ARG",
                   help="extra arg(s) appended to every rs7c build, repeatable, shlex-split")
    p.add_argument("--workdir", default=str(DEFAULT_WORKDIR), help="binaries/logs/cache live here")
    p.add_argument("--timeout", type=float, default=30.0, help="run timeout per program/side, seconds")
    p.add_argument("--compile-timeout", type=float, default=120.0, help="rs7c timeout per program, seconds")
    p.add_argument("-j", "--jobs", type=int, default=4, help="parallel workers (default 4)")
    p.add_argument("--filter", default="", help="only programs whose id contains SUBSTR")
    p.add_argument("--ignore-trailing-ws", action="store_true",
                   help="ignore trailing spaces/tabs per line and trailing blank lines")
    p.add_argument("--keep-exe", action="store_true", help="keep compiled executables")
    p.add_argument("--report-json", default=None, help="JSON report path (default reports/compare-reference.json)")
    p.add_argument("--report-md", default=None, help="Markdown report path (default reports/compare-reference.md)")
    p.add_argument("--no-report", action="store_true", help="do not write reports")
    p.add_argument("--list", action="store_true", help="list selected programs and exit")
    p.add_argument("-q", "--quiet", action="store_true", help="only print the final summary")
    return p.parse_args(_normalize_extra_arg_argv(argv))


def main(argv=None) -> int:
    args = parse_args(argv)
    official_root = Path(args.official_root)
    tokens = args.programs if args.programs else list(DEFAULT_PROGRAMS)
    jobs = [resolve_program(t, official_root) for t in tokens]
    # De-duplicate by resolved path/id, preserving order.
    seen, uniq = set(), []
    for job in jobs:
        key = str(job.path) if job.path else job.id
        if key not in seen:
            seen.add(key)
            uniq.append(job)
    if args.filter:
        uniq = [j for j in uniq if args.filter in j.id]
    if args.list:
        for job in uniq:
            print(job.id)
        print(f"{len(uniq)} programs", file=sys.stderr)
        return 0
    if not uniq:
        print("compare_reference: error: no programs selected", file=sys.stderr)
        return 2

    rs7c = shlex.split(args.rs7c)
    reference = shlex.split(args.reference)
    extra_args = []
    for value in args.extra_args or []:
        extra_args.extend(shlex.split(value))
    workdir = Path(args.workdir).absolute()
    for sub in ("logs", "bin", "cache"):
        (workdir / sub).mkdir(parents=True, exist_ok=True)
    cfg = Config(rs7c=rs7c, rs7c_text=args.rs7c, reference=reference, reference_text=args.reference,
                 baseline_dir=Path(args.baseline_dir) if args.baseline_dir else None,
                 includes=[Path(p).absolute() for p in args.includes], extra_args=tuple(extra_args),
                 workdir=workdir, timeout=args.timeout, compile_timeout=args.compile_timeout,
                 jobs=max(1, args.jobs), ignore_trailing_ws=args.ignore_trailing_ws,
                 keep_exe=args.keep_exe, env=make_env(rs7c))
    cfg.problem, cfg.problem_status = preflight(cfg)
    if cfg.problem:
        print(f"compare_reference: {cfg.problem_status}: {cfg.problem}", file=sys.stderr)

    results_by_key = {}
    interrupted = False
    try:
        with futures.ThreadPoolExecutor(max_workers=cfg.jobs) as pool:
            futs = {pool.submit(run_one, job, cfg): job for job in uniq}
            done = 0
            for fut in futures.as_completed(futs):
                job = futs[fut]
                res = fut.result()
                results_by_key[str(job.path) if job.path else job.id] = res
                done += 1
                if not args.quiet:
                    extra = f" - {res.message}" if res.message and res.status != PASS else ""
                    print(f"[{done}/{len(uniq)}] {res.status:<18} {res.id}{extra}", flush=True)
    except KeyboardInterrupt:
        interrupted = True
        print("compare_reference: interrupted; writing partial results", file=sys.stderr)

    results = []
    for job in uniq:
        res = results_by_key.get(str(job.path) if job.path else job.id)
        if res is None:
            res = Result(id=job.id, path=str(job.path) if job.path else "", status=INTERNAL_ERROR,
                         message="not run (interrupted)")
        results.append(res)
    command_text = " ".join(["compare_reference.py"] + (argv or sys.argv[1:]))
    report = build_summary(results, cfg, command_text, interrupted)
    if not args.no_report:
        json_path = Path(args.report_json) if args.report_json else DEFAULT_REPORT_DIR / "compare-reference.json"
        md_path = Path(args.report_md) if args.report_md else DEFAULT_REPORT_DIR / "compare-reference.md"
        write_reports(report, json_path.absolute(), md_path.absolute())
    s = report["summary"]
    counts = ", ".join(f"{k}={v}" for k, v in s["counts"].items())
    print(f"compare_reference: {s['total']} selected, {s['passed']} matched, {s['failed']} not matched ({counts})")
    if cfg.problem and not any(r.status == PASS for r in results):
        return 2
    if interrupted:
        return 130
    return 0 if s["failed"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
