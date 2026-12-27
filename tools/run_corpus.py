#!/usr/bin/env python3
"""Parallel end-to-end runner for the rs7c Seed7 compiler.

For every selected .sd7 source the runner

  1. runs   <rs7c...> build <src> -o <exe> --cache-dir <workdir>/cache [-I dir ...]
  2. runs   <exe> with a timeout (cwd = source directory, stdin = /dev/null)
  3. classifies the outcome and records timings plus stdout/stderr tails.

Results are cached per source (mtime_ns + size + compiler command + options), so
interrupted or repeated runs resume instead of recompiling everything.
See README.md for the full description.

`--exclude-network` marks the four network programs that need live network
access (file_transfer/send_file, file_transfer/receive_file,
web_programming/crawl_google_results, web_programming/instagram_video) as
`skipped` without invoking the compiler; they are reported separately and do
not count as failures.  `--extra-arg` (repeatable) appends extra tokens to
every `rs7c build` invocation (each value is shlex-split).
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
REFERENCES = Path("/work/references")
ALGORITHMS_ROOT = REFERENCES / "TheAlgorithms-Seed7"
ALGORITHMS_LIB = ALGORITHMS_ROOT / "lib"
OFFICIAL_ROOT = REFERENCES / "seed7" / "prg"
COMPILER_DIR = Path("/work/compiler")
DEFAULT_WORKDIR = TOOLS_DIR / "build" / "corpus"
DEFAULT_REPORT_DIR = TOOLS_DIR / "reports"

CACHE_VERSION = 1
TAIL_BYTES = 4000
MESSAGE_MAX = 300
SAVE_EVERY = 50

PASS = "pass"
COMPILE_ERROR = "compile_error"
COMPILE_TIMEOUT = "compile_timeout"
RUNTIME_ERROR = "runtime_error"
CRASH = "crash"
TIMEOUT = "timeout"
NO_PASS_LINE = "no_pass_line"
CLI_MISSING = "cli_missing"
INTERNAL_ERROR = "internal_error"
NOT_RUN = "not_run"
SKIPPED = "skipped"
STATUSES = (PASS, COMPILE_ERROR, COMPILE_TIMEOUT, RUNTIME_ERROR, CRASH, TIMEOUT,
            NO_PASS_LINE, CLI_MISSING, INTERNAL_ERROR, NOT_RUN, SKIPPED)

# Programs that need live network access to sockets / remote hosts.  With
# --exclude-network they are reported as `skipped` instead of being run.
NETWORK_PROGRAMS = frozenset({
    "file_transfer/send_file.sd7",
    "file_transfer/receive_file.sd7",
    "web_programming/crawl_google_results.sd7",
    "web_programming/instagram_video.sd7",
})
NETWORK_BASENAMES = frozenset(Path(x).name for x in NETWORK_PROGRAMS)


def is_network_job(job: Job) -> bool:
    """True if `job` is one of NETWORK_PROGRAMS, however it was discovered."""
    jid = job.id.replace("\\", "/")
    if jid in NETWORK_PROGRAMS or any(jid.endswith("/" + x) for x in NETWORK_PROGRAMS):
        return True
    # Discovered from its own directory (or a single file): id is the bare
    # filename and the category component carries the directory name.
    if "/" not in jid:
        return f"{job.category}/{jid}" in NETWORK_PROGRAMS
    return False


class DiscoveryError(Exception):
    pass


@dataclasses.dataclass(frozen=True)
class Job:
    id: str          # path relative to its root, POSIX separators
    path: Path       # absolute source path
    category: str    # first path component, or the root directory name

    @property
    def slug(self) -> str:
        safe = re.sub(r"[^A-Za-z0-9_.-]+", "_", self.id).strip("_")[:120]
        digest = hashlib.sha1(str(self.path).encode("utf-8")).hexdigest()[:8]
        return f"{safe}-{digest}"


@dataclasses.dataclass
class Result:
    id: str
    path: str
    category: str
    status: str
    passed: bool = False
    exit_code: int | None = None
    compile_seconds: float = 0.0
    run_seconds: float = 0.0
    message: str = ""
    compile_tail: str = ""
    stdout_tail: str = ""
    stderr_tail: str = ""
    cached: bool = False


@dataclasses.dataclass
class Config:
    corpus: str
    rs7c: list
    rs7c_text: str
    includes: list
    workdir: Path
    jobs: int
    timeout: float
    compile_timeout: float
    require_pass_line: bool
    rerun_failed: bool
    use_cache: bool
    keep_exe: bool
    keep_logs: bool
    env: dict
    exclude_network: bool = False
    extra_args: tuple = ()


# ---------------------------------------------------------------- discovery

def discover(corpus: str, paths: list) -> list:
    """Return the sorted, de-duplicated list of Jobs for the corpus."""
    if corpus == "algorithms":
        roots = [Path(p) for p in paths] or [ALGORITHMS_ROOT]
    elif corpus == "official":
        roots = [Path(p) for p in paths] or [OFFICIAL_ROOT]
    elif corpus == "files":
        if not paths:
            raise DiscoveryError("--corpus files needs --paths FILE_OR_DIR ...")
        roots = [Path(p) for p in paths]
    else:
        raise DiscoveryError(f"unknown corpus {corpus!r}")

    found = {}
    for root in roots:
        root = root.absolute()
        if root.is_file():
            if root.suffix != ".sd7":
                raise DiscoveryError(f"not a .sd7 file: {root}")
            base, files = root.parent, [root]
        elif root.is_dir():
            base = root
            files = sorted(p for p in root.rglob("*.sd7") if p.is_file())
        else:
            raise DiscoveryError(f"no such file or directory: {root}")
        for path in files:
            key = str(path)
            if key in found:
                continue
            rel = path.relative_to(base).as_posix()
            category = rel.split("/")[0] if "/" in rel else base.name
            found[key] = Job(id=rel, path=path, category=category)
    return sorted(found.values(), key=lambda j: (j.id, str(j.path)))


def select_jobs(jobs: list, substr: str, limit: int) -> list:
    if substr:
        jobs = [j for j in jobs if substr in j.id]
    if limit and limit > 0:
        jobs = jobs[:limit]
    return jobs


# ---------------------------------------------------------------- processes

_LIVE = set()
_LIVE_LOCK = threading.Lock()


def _kill(proc: subprocess.Popen) -> None:
    try:
        if os.name == "posix":
            os.killpg(proc.pid, signal.SIGKILL)
        else:
            proc.kill()
    except OSError:
        pass


def kill_all() -> None:
    with _LIVE_LOCK:
        procs = list(_LIVE)
    for proc in procs:
        _kill(proc)


def spawn(argv: list, *, cwd: Path, env: dict, timeout: float, out, err) -> tuple:
    """Run argv; returns (returncode, timed_out). Kills the whole group on timeout."""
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


def read_tail(path: Path, limit: int = TAIL_BYTES) -> str:
    """Last `limit` bytes of a log file, CRLF-normalised. Safe for huge output."""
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
    if truncated:
        text = f"[... {size - limit} bytes omitted ...]\n" + text
    return text


def has_pass_line(path: Path) -> bool:
    """True if some line (streamed, so huge output is fine) starts with 'PASS '."""
    with path.open("rb") as fh:
        for line in fh:
            if line.rstrip(b"\r\n").startswith(b"PASS "):
                return True
    return False


def clip(text: str, limit: int = MESSAGE_MAX) -> str:
    text = " ".join(text.split())
    return text if len(text) <= limit else text[: limit - 3] + "..."


def compile_message(tail: str) -> str:
    lines = [ln.strip() for ln in tail.splitlines() if ln.strip()]
    if not lines:
        return "no compiler output"
    for ln in lines:
        if "error" in ln.lower():
            return clip(ln)
    return clip(lines[-1])


def first_stderr_line(tail: str) -> str:
    for ln in tail.splitlines():
        if ln.strip():
            return clip(ln)
    return ""


def signal_name(rc: int) -> str:
    try:
        return signal.Signals(-rc).name
    except ValueError:
        return f"signal {-rc}"


# ---------------------------------------------------------------- CLI handling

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


def preflight(rs7c: list, env: dict, timeout: float = 60.0):
    """Return None if the CLI answers `--help`, else a human-readable reason."""
    if not rs7c:
        return "--rs7c is empty"
    exe = rs7c[0]
    if os.path.dirname(exe):
        if not os.path.exists(exe):
            return f"rs7c executable not found: {exe}"
    elif shutil.which(exe, path=env.get("PATH")) is None:
        return f"rs7c executable not on PATH: {exe}"
    try:
        cp = subprocess.run(rs7c + ["--help"], env=env, capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return "`rs7c --help` timed out"
    except OSError as exc:
        return f"cannot start rs7c: {exc}"
    err = cp.stderr.decode("utf-8", errors="replace")
    for marker in ("No module named", "cannot be directly executed"):
        if marker in err:
            return "rs7c not importable: " + first_stderr_line(err)
    return None


def compile_argv(cfg: Config, job: Job, exe: Path) -> list:
    argv = [*cfg.rs7c, "build", str(job.path), "-o", str(exe),
            "--cache-dir", str(cfg.workdir / "cache")]
    for inc in cfg.includes:
        argv += ["-I", str(inc)]
    argv += [str(a) for a in cfg.extra_args]
    return argv


# ---------------------------------------------------------------- per-source work

def run_one(job: Job, cfg: Config) -> Result:
    """Compile and run one source. Never raises; failures become statuses."""
    res = Result(id=job.id, path=str(job.path), category=job.category, status=INTERNAL_ERROR)
    logs = cfg.workdir / "logs"
    exe = cfg.workdir / "bin" / job.slug
    clog = logs / f"{job.slug}.compile.log"
    olog = logs / f"{job.slug}.stdout"
    elog = logs / f"{job.slug}.stderr"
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
            res.message = f"rs7c exit {rc}: {compile_message(res.compile_tail)}"
            return res
        if not exe.is_file():
            res.status, res.message = COMPILE_ERROR, "rs7c exited 0 but produced no executable"
            return res

        t1 = time.monotonic()
        with olog.open("wb") as out, elog.open("wb") as err:
            run_env = dict(cfg.env)
            run_env["RS7_PROGRAM_DIR"] = str(job.path.parent.resolve())
            seed7_lib = Path(__file__).resolve().parent.parent / "references" / "seed7" / "lib"
            if seed7_lib.is_dir():
                run_env["RS7_LIB_DIR"] = str(seed7_lib)
            # Headless keyboard simulation: graph-keyboard readers
            # see 'q' at EOF so draw-and-exit and event-loop programs
            # terminate as if the user pressed q.
            run_env["RS7_QUIT_KEY"] = "q"
            rc, timed_out = spawn([str(exe)], cwd=job.path.parent, env=run_env,
                                  timeout=cfg.timeout, out=out, err=err)
        res.run_seconds = round(time.monotonic() - t1, 3)
        res.stdout_tail = read_tail(olog)
        res.stderr_tail = read_tail(elog)
        if timed_out:
            res.status, res.message = TIMEOUT, f"exceeded {cfg.timeout:g}s"
        elif rc < 0:
            res.status, res.exit_code = CRASH, rc
            res.message = f"killed by {signal_name(rc)}"
        elif rc != 0:
            res.status, res.exit_code = RUNTIME_ERROR, rc
            res.message = f"exit code {rc}: {first_stderr_line(res.stderr_tail)}".rstrip(": ")
        else:
            res.exit_code = 0
            if cfg.require_pass_line and not has_pass_line(olog):
                res.status, res.message = NO_PASS_LINE, "exit 0 but no stdout line starts with 'PASS '"
            else:
                res.status, res.passed = PASS, True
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
        if res.status == PASS and not cfg.keep_logs:
            for log in (clog, olog, elog):
                log.unlink(missing_ok=True)


# ---------------------------------------------------------------- cache

def cache_key(job: Job, cfg: Config) -> dict:
    st = job.path.stat()
    return {"mtime_ns": st.st_mtime_ns, "size": st.st_size, "rs7c": cfg.rs7c_text,
            "extra_args": [str(a) for a in cfg.extra_args],
            "includes": [str(p) for p in cfg.includes],
            "timeout": cfg.timeout, "compile_timeout": cfg.compile_timeout,
            "require_pass_line": cfg.require_pass_line}


def load_cache(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    if not isinstance(data, dict) or data.get("version") != CACHE_VERSION:
        return {}
    entries = data.get("entries")
    return entries if isinstance(entries, dict) else {}


def save_cache(path: Path, entries: dict) -> None:
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps({"version": CACHE_VERSION, "entries": entries}, indent=1),
                   encoding="utf-8")
    os.replace(tmp, path)


# ---------------------------------------------------------------- orchestration

def execute(jobs: list, cfg: Config, cache: dict, cache_path: Path, quiet: bool,
            problem) -> tuple:
    """Returns (results_by_path, interrupted)."""
    by_path = {}
    todo = []
    for job in jobs:
        if cfg.exclude_network and is_network_job(job):
            by_path[str(job.path)] = Result(
                id=job.id, path=str(job.path), category=job.category, status=SKIPPED,
                message="skipped (--exclude-network): network program")
            continue
        key = cache_key(job, cfg)
        entry = cache.get(str(job.path)) if cfg.use_cache else None
        if entry and entry.get("key") == key:
            cached = entry["result"]
            if not (cfg.rerun_failed and cached.get("status") != PASS):
                res = Result(**cached)
                res.cached = True
                by_path[str(job.path)] = res
                continue
        todo.append(job)

    total = len(jobs)
    done = len(by_path)
    if not quiet:
        for idx, res in enumerate(by_path.values(), start=1):
            done_line(idx, total, res)
    if problem:
        for job in todo:
            by_path[str(job.path)] = Result(id=job.id, path=str(job.path), category=job.category,
                                            status=CLI_MISSING, message=problem)
            done += 1
            if not quiet:
                done_line(done, total, by_path[str(job.path)])
        return by_path, False

    interrupted = False
    keys = {str(j.path): cache_key(j, cfg) for j in todo}
    pool = futures.ThreadPoolExecutor(max_workers=cfg.jobs)
    pending = {pool.submit(run_one, job, cfg): job for job in todo}
    since_save = 0
    try:
        for fut in futures.as_completed(pending):
            job = pending[fut]
            res = fut.result()
            by_path[str(job.path)] = res
            done += 1
            if not quiet:
                done_line(done, total, res)
            if cfg.use_cache and res.status != CLI_MISSING:
                cache[str(job.path)] = {"key": keys[str(job.path)], "result": dataclasses.asdict(res)}
                since_save += 1
                if since_save >= SAVE_EVERY:
                    save_cache(cache_path, cache)
                    since_save = 0
    except KeyboardInterrupt:
        interrupted = True
        for fut in pending:
            fut.cancel()
        kill_all()
        print("run_corpus: interrupted; writing partial results", file=sys.stderr)
    finally:
        pool.shutdown(wait=True, cancel_futures=True)
        if cfg.use_cache:
            save_cache(cache_path, cache)
    return by_path, interrupted


def done_line(done: int, total: int, res: Result) -> None:
    tag = "cached" if res.cached else ""
    timing = f"c{res.compile_seconds:.1f}s r{res.run_seconds:.1f}s" if not res.cached else ""
    extra = f" - {res.message}" if res.message and res.status != PASS else ""
    print(f"[{done:>{len(str(total))}}/{total}] {res.status:<14} {tag:<6} {res.id} {timing}{extra}",
          flush=True)


# ---------------------------------------------------------------- reporting

def build_summary(cfg: Config, args_text: str, jobs: list, by_path: dict, interrupted: bool) -> dict:
    results = []
    for job in jobs:
        res = by_path.get(str(job.path))
        if res is None:
            res = Result(id=job.id, path=str(job.path), category=job.category, status=NOT_RUN,
                         message="not run (interrupted)")
        results.append(res)

    counts = Counter(r.status for r in results)
    passed = counts[PASS]
    skipped = counts[SKIPPED]
    total = len(results)
    attempted = total - skipped
    by_cat = defaultdict(lambda: {"total": 0, "pass": 0, "fail": 0, "skipped": 0,
                                  "statuses": Counter()})
    for r in results:
        cat = by_cat[r.category]
        cat["total"] += 1
        if r.status == SKIPPED:
            cat["skipped"] += 1
        elif r.passed:
            cat["pass"] += 1
        else:
            cat["fail"] += 1
        cat["statuses"][r.status] += 1
    ranked = sorted(results, key=lambda r: r.compile_seconds + r.run_seconds, reverse=True)
    summary = {
        "total": total,
        "attempted": attempted,
        "passed": passed,
        "failed": attempted - passed,
        "skipped": skipped,
        "pass_rate": round(100.0 * passed / attempted, 2) if attempted else 0.0,
        "cached": sum(1 for r in results if r.cached),
        "interrupted": interrupted,
        "counts": {s: counts[s] for s in STATUSES if counts[s]},
        "by_category": {k: {"total": v["total"], "pass": v["pass"], "fail": v["fail"],
                            "skipped": v["skipped"], "statuses": dict(v["statuses"])}
                        for k, v in sorted(by_cat.items())},
        "timing": {
            "compile_total_s": round(sum(r.compile_seconds for r in results), 2),
            "run_total_s": round(sum(r.run_seconds for r in results), 2),
            "slowest": [{"id": r.id, "compile_s": r.compile_seconds, "run_s": r.run_seconds}
                        for r in ranked[:10]],
        },
    }
    return {
        "generated_at": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "corpus": cfg.corpus,
        "command": args_text,
        "config": {"jobs": cfg.jobs, "timeout": cfg.timeout, "compile_timeout": cfg.compile_timeout,
                   "rs7c": cfg.rs7c_text, "includes": [str(p) for p in cfg.includes],
                   "require_pass_line": cfg.require_pass_line, "workdir": str(cfg.workdir),
                   "exclude_network": cfg.exclude_network,
                   "extra_args": [str(a) for a in cfg.extra_args]},
        "summary": summary,
        "results": [dataclasses.asdict(r) for r in results],
    }


def md_cell(text: str, limit: int = 200) -> str:
    return clip(text, limit).replace("|", "\\|")


def render_markdown(report: dict) -> str:
    s = report["summary"]
    out = [f"# rs7c corpus report: {report['corpus']}", "",
           f"Generated: {report['generated_at']}  ",
           f"Command: `{report['command']}`", "",
           f"- Selected: **{s['total']}**, passed: **{s['passed']}** ({s['pass_rate']}% of attempted), "
           f"failed: **{s['failed']}**, skipped: **{s.get('skipped', 0)}**, from cache: {s['cached']}"
           + (", **INTERRUPTED**" if s["interrupted"] else ""),
           f"- Time: compile {s['timing']['compile_total_s']}s, run {s['timing']['run_total_s']}s (summed over workers)",
           "", "## Status counts", "", "| status | count |", "|---|---:|"]
    out += [f"| {k} | {v} |" for k, v in s["counts"].items()]
    out += ["", "## By category", "", "| category | total | pass | fail | skipped | pass % |", "|---|---:|---:|---:|---:|---:|"]
    for cat, v in s["by_category"].items():
        att = v["total"] - v.get("skipped", 0)
        pct = round(100.0 * v["pass"] / att, 1) if att else 0.0
        out.append(f"| {md_cell(cat, 80)} | {v['total']} | {v['pass']} | {v['fail']} | {v.get('skipped', 0)} | {pct} |")
    skipped_rows = [r for r in report["results"] if r["status"] == SKIPPED]
    if skipped_rows:
        out += ["", "## Skipped (network programs, --exclude-network)", "",
                "| program | message |", "|---|---|"]
        out += [f"| {md_cell(r['id'], 120)} | {md_cell(r['message'])} |" for r in skipped_rows]
        out.append("")
    failures = [r for r in report["results"] if r["status"] not in (PASS, SKIPPED)]
    by_status = defaultdict(list)
    for r in failures:
        by_status[r["status"]].append(r)
    out += ["", "## Failures", ""]
    if not failures:
        out.append("None.")
    for status in STATUSES:
        rows = by_status.get(status)
        if not rows:
            continue
        out += [f"### {status} ({len(rows)})", "", "| program | exit | message |", "|---|---:|---|"]
        out += [f"| {md_cell(r['id'], 120)} | {'' if r['exit_code'] is None else r['exit_code']} "
                f"| {md_cell(r['message'])} |" for r in rows]
        out.append("")
    return "\n".join(out) + "\n"


def write_reports(report: dict, json_path: Path | None, md_path: Path | None) -> None:
    for path, text in ((json_path, json.dumps(report, indent=1)), (md_path, render_markdown(report))):
        if path is None:
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


# ---------------------------------------------------------------- CLI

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


def parse_args(argv: list | None):
    p = argparse.ArgumentParser(description="Parallel end-to-end corpus runner for rs7c.")
    p.add_argument("--corpus", choices=["algorithms", "official", "files"], required=True)
    p.add_argument("--paths", nargs="*", default=[],
                   help="algorithms/official: override the root(s); files: .sd7 files or directories")
    p.add_argument("-j", "--jobs", type=int, default=16, help="parallel workers (default 16)")
    p.add_argument("--filter", default="", help="only sources whose relative id contains SUBSTR")
    p.add_argument("--limit", type=int, default=0, help="run at most N sources (after sorting)")
    p.add_argument("--timeout", type=float, default=30.0, help="run timeout per program, seconds")
    p.add_argument("--compile-timeout", type=float, default=60.0, help="rs7c timeout per program, seconds")
    p.add_argument("--rs7c", default="python3 -m rs7c",
                   help='compiler command, e.g. "python3 -m rs7c" or /work/rs7c')
    p.add_argument("-I", "--include", dest="includes", action="append", default=[], metavar="DIR",
                   help="extra -I directory passed to rs7c build (repeatable)")
    p.add_argument("--no-default-include", action="store_true",
                   help="do not pass the default -I (algorithms lib/) for the algorithms corpus")
    p.add_argument("--workdir", default=str(DEFAULT_WORKDIR), help="cache, logs and binaries live here")
    p.add_argument("--report-json", default=None, help="JSON report path (default reports/corpus-<name>.json)")
    p.add_argument("--report-md", default=None, help="Markdown report path (default reports/corpus-<name>.md)")
    p.add_argument("--no-report", action="store_true", help="do not write JSON/Markdown reports")
    p.add_argument("--rerun-failed", action="store_true", help="ignore cached non-pass results")
    p.add_argument("--exclude-network", action="store_true",
                   help="skip the 4 network programs (file_transfer/send_file, "
                        "file_transfer/receive_file, web_programming/crawl_google_results, "
                        "web_programming/instagram_video) and report them as skipped")
    p.add_argument("--extra-arg", dest="extra_args", action="append", default=[], metavar="ARG",
                   help="extra argument(s) appended to every `rs7c build` invocation; "
                        "repeatable and each value is shlex-split, e.g. --extra-arg --lenient")
    p.add_argument("--no-cache", action="store_true", help="ignore the cache for this run")
    p.add_argument("--pass-line", choices=["auto", "yes", "no"], default="auto",
                   help="require a 'PASS ' stdout line (auto: yes for algorithms, no otherwise)")
    p.add_argument("--keep-exe", action="store_true", help="keep built executables")
    p.add_argument("--keep-logs", action="store_true", help="keep logs of passing programs")
    p.add_argument("--list", action="store_true", help="print the selected source ids and exit")
    p.add_argument("-q", "--quiet", action="store_true", help="only print the final summary")
    return p.parse_args(_normalize_extra_arg_argv(argv))


def main(argv: list | None = None) -> int:
    args = parse_args(argv)
    try:
        jobs = select_jobs(discover(args.corpus, args.paths), args.filter, args.limit)
    except DiscoveryError as exc:
        print(f"run_corpus: error: {exc}", file=sys.stderr)
        return 2
    if not jobs:
        print("run_corpus: error: no .sd7 sources selected", file=sys.stderr)
        return 2
    if args.list:
        print("\n".join(j.id for j in jobs))
        print(f"{len(jobs)} sources", file=sys.stderr)
        return 0

    rs7c = shlex.split(args.rs7c)
    if not rs7c:
        print("run_corpus: error: --rs7c is empty", file=sys.stderr)
        return 2
    includes = [Path(p).absolute() for p in args.includes]
    if args.corpus == "algorithms" and not args.no_default_include and ALGORITHMS_LIB.is_dir():
        includes.insert(0, ALGORITHMS_LIB)
    require = {"auto": args.corpus == "algorithms", "yes": True, "no": False}[args.pass_line]

    workdir = Path(args.workdir).absolute()
    for sub in ("logs", "bin", "cache"):
        (workdir / sub).mkdir(parents=True, exist_ok=True)
    env = make_env(rs7c)
    extra_args = []
    for value in args.extra_args or []:
        extra_args.extend(shlex.split(value))
    cfg = Config(corpus=args.corpus, rs7c=rs7c, rs7c_text=args.rs7c, includes=includes,
                 workdir=workdir, jobs=max(1, args.jobs), timeout=args.timeout,
                 compile_timeout=args.compile_timeout, require_pass_line=require,
                 rerun_failed=args.rerun_failed, use_cache=not args.no_cache,
                 keep_exe=args.keep_exe, keep_logs=args.keep_logs, env=env,
                 exclude_network=args.exclude_network, extra_args=tuple(extra_args))

    cache_path = workdir / "results-cache.json"
    cache = load_cache(cache_path)
    problem = preflight(rs7c, env)
    if problem:
        print(f"run_corpus: rs7c CLI not available: {problem}", file=sys.stderr)
        print("run_corpus: sources without a cached result are reported as cli_missing", file=sys.stderr)

    started = time.monotonic()
    by_path, interrupted = execute(jobs, cfg, cache, cache_path, args.quiet, problem)
    report = build_summary(cfg, " ".join(["run_corpus.py"] + (argv or sys.argv[1:])), jobs, by_path, interrupted)

    s = report["summary"]
    if not args.no_report:
        json_path = Path(args.report_json) if args.report_json else DEFAULT_REPORT_DIR / f"corpus-{args.corpus}.json"
        md_path = Path(args.report_md) if args.report_md else DEFAULT_REPORT_DIR / f"corpus-{args.corpus}.md"
        write_reports(report, json_path.absolute(), md_path.absolute())
        report_note = f"reports: {json_path.absolute()} , {md_path.absolute()}"
    else:
        report_note = "reports: not written (--no-report)"
    counts = ", ".join(f"{k}={v}" for k, v in s["counts"].items())
    print(f"rs7c corpus {args.corpus}: {s['total']} selected, {s['passed']} passed "
          f"({s['pass_rate']}%), {s['failed']} failed, {s['cached']} cached, "
          f"wall {time.monotonic() - started:.1f}s")
    print(f"  {counts}")
    print(f"  {report_note}")
    if problem:
        return 2
    if interrupted:
        return 130
    return 0 if s["failed"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
