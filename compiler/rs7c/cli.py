"""rs7c command line driver (owned by main agent)."""
from __future__ import annotations

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from . import __version__


def _repo_root() -> Path:
    # compiler/rs7c/cli.py -> repo root is two levels above package dir
    return Path(__file__).resolve().parent.parent.parent


def _find_cargo() -> str | None:
    found = shutil.which("cargo")
    if found:
        return found
    for cand in ("/usr/local/cargo/bin/cargo", str(Path.home() / ".cargo/bin/cargo")):
        if os.path.exists(cand):
            return cand
    return None


def _find_rustc() -> str:
    found = shutil.which("rustc")
    if found:
        return found
    for cand in ("/usr/local/cargo/bin/rustc", str(Path.home() / ".cargo/bin/rustc")):
        if os.path.exists(cand):
            return cand
    raise RuntimeError("rustc not found on PATH (try: export PATH=/usr/local/cargo/bin:$PATH)")


_JOBS_FRONTEND_OK: bool | None = None


def _rustc_supports_jobs_frontend(rustc: str) -> bool:
    """Probe for rustc's parallel frontend (`--jobs-frontend`),
    which needs RUSTC_BOOTSTRAP=1 on stable toolchains. Probed
    once per process; falls back gracefully when unsupported."""
    global _JOBS_FRONTEND_OK
    if _JOBS_FRONTEND_OK is not None:
        return _JOBS_FRONTEND_OK
    _JOBS_FRONTEND_OK = False
    try:
        env = dict(os.environ)
        env["RUSTC_BOOTSTRAP"] = "1"
        res = subprocess.run(
            [rustc, "-Z", "unstable-options", "--jobs-frontend=2", "--version"],
            env=env, capture_output=True, timeout=30,
        )
        _JOBS_FRONTEND_OK = res.returncode == 0
    except Exception:
        _JOBS_FRONTEND_OK = False
    return _JOBS_FRONTEND_OK


def _runtime_dir(args) -> Path:
    candidates = []
    if getattr(args, "runtime_dir", None):
        candidates.append(Path(args.runtime_dir))
    if os.environ.get("RS7_RUNTIME_DIR"):
        candidates.append(Path(os.environ["RS7_RUNTIME_DIR"]))
    candidates += [
        _repo_root() / "runtime",
        Path.cwd() / "runtime",
        Path(__file__).resolve().parent / "runtime",
    ]
    for c in candidates:
        if (c / "Cargo.toml").exists():
            return c.resolve()
    raise RuntimeError("rs7_runtime crate not found (looked in: " + ", ".join(map(str, candidates)) + ")")


def _runtime_artifacts(args, build_if_missing: bool = True) -> tuple[Path, Path]:
    rdir = _runtime_dir(args)
    target = Path(os.environ.get("CARGO_TARGET_DIR", str(rdir / "target")))
    profile = "release"
    rlib = target / profile / "librs7_runtime.rlib"
    deps = target / profile / "deps"
    if not rlib.exists() and build_if_missing:
        cargo = _find_cargo()
        if not cargo:
            raise RuntimeError("librs7_runtime.rlib missing and cargo not found")
        env = os.environ.copy()
        cargo_bin = str(Path(cargo).parent)
        env["PATH"] = cargo_bin + os.pathsep + env.get("PATH", "")
        sys.stderr.write("[rs7c] building runtime crate (cargo build --release) ...\n")
        res = subprocess.run(
            [cargo, "build", "--release", "--manifest-path", str(rdir / "Cargo.toml")],
            cwd=str(rdir), env=env, text=True, capture_output=True,
        )
        if res.returncode != 0:
            sys.stderr.write(res.stdout + res.stderr)
            raise RuntimeError("failed to build rs7_runtime")
    if not rlib.exists():
        # Fallback: newest librs7_runtime-*.rlib inside deps/.
        candidates = sorted(deps.glob("librs7_runtime-*.rlib"), key=lambda p: p.stat().st_mtime)
        if candidates:
            rlib = candidates[-1]
        else:
            raise RuntimeError(f"runtime library not found: {rlib}")
    # Dependency search dirs: classic deps/ plus the per-crate
    # build/<crate>/<hash>/out/ directories used by current Cargo.
    search_dirs = [deps]
    build_dir = target / profile / "build"
    if build_dir.is_dir():
        search_dirs.extend(sorted(p for p in build_dir.glob("*/*/out") if p.is_dir()))
    return rlib, search_dirs


def _default_include_dirs(source: Path) -> list[str]:
    inc: list[str] = []
    # Auto-detect the TheAlgorithms-Seed7 helper library for that corpus.
    parts = [p.lower() for p in source.resolve().parts]
    for i in range(len(parts) - 1):
        if parts[i] == "thealgorithms-seed7":
            libdir = Path(*source.resolve().parts[: i + 1]) / "lib"
            if libdir.is_dir():
                inc.append(str(libdir))
            break
    # Official Seed7 distribution layout (.../seed7/prg + .../seed7/lib):
    # s7c.sd7 (the Seed7 compiler itself) includes comp/*.s7i from the
    # sibling lib/ directory; add it for that source only so include
    # resolution for other programs is unchanged.
    for i in range(len(parts) - 1):
        if parts[i] == "seed7" and parts[i + 1] == "prg" and source.name in (
                "s7c.sd7", "confval.sd7", "chk_all.sd7"):
            libdir = Path(*source.resolve().parts[: i + 1]) / "lib"
            if libdir.is_dir() and str(libdir) not in inc:
                inc.append(str(libdir))
            break
    return inc


def _parse(source: Path, inc_dirs: list[str]):
    from .frontend import parse_file  # imported lazily so --help works without frontend

    dirs = list(inc_dirs) + _default_include_dirs(source)
    # De-duplicate while preserving order.
    seen = set()
    uniq = []
    for d in dirs:
        key = os.path.abspath(d)
        if key not in seen:
            seen.add(key)
            uniq.append(d)
    return parse_file(str(source), include_dirs=uniq)


def _emit_rust(source: Path, inc_dirs: list[str], strict: bool, source_name: str | None = None) -> str:
    from .backend import generate_rust

    program = _parse(source, inc_dirs)
    if source_name is None:
        source_name = source.stem
    return generate_rust(program, source_name=source_name, strict=strict)


def _format_compiler_error(exc: BaseException) -> str:
    # ParseError / CodegenError carry path/line/column/message.
    path = getattr(exc, "path", None)
    line = getattr(exc, "line", None)
    col = getattr(exc, "column", getattr(exc, "col", None))
    msg = getattr(exc, "message", None) or str(exc)
    if path is not None and line is not None:
        loc = f"{path}:{line}"
        if col is not None:
            loc += f":{col}"
        return f"{loc}: error: {msg}"
    return f"error: {msg}"


def _safe_stem(name: str) -> str:
    out = "".join(c if (c.isalnum() or c in "._-") else "_" for c in name)
    return out or "program"


def cmd_check(args) -> int:
    try:
        program = _parse(Path(args.source), args.include)
    except Exception as exc:  # ParseError and friends
        sys.stderr.write(_format_compiler_error(exc) + "\n")
        return 1
    funcs = [getattr(x, "name", "?") for x in program.items if type(x).__name__ == "FuncDecl"]
    print(f"ok: {args.source}: {len(program.items)} declarations, {len(funcs)} functions, "
          f"{len(program.included_files)} included files")
    return 0


def cmd_emit(args) -> int:
    src = Path(args.source)
    try:
        text = _emit_rust(src, args.include, strict=not args.lenient)
    except Exception as exc:
        sys.stderr.write(_format_compiler_error(exc) + "\n")
        return 1
    if args.output == "-":
        sys.stdout.write(text)
    else:
        out = Path(args.output) if args.output else src.with_suffix(".rs")
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(text, encoding="utf-8")
        print(str(out))
    return 0


def _build(args, out: Path) -> int:
    src = Path(args.source).resolve()
    if not src.exists():
        sys.stderr.write(f"error: source file not found: {src}\n")
        return 1
    try:
        rust_text = _emit_rust(src, args.include, strict=not args.lenient)
    except Exception as exc:
        sys.stderr.write(_format_compiler_error(exc) + "\n")
        return 1

    cache = Path(args.cache_dir) if getattr(args, "cache_dir", None) else Path(tempfile.gettempdir()) / "rs7c-cache"
    cache.mkdir(parents=True, exist_ok=True)
    digest = hashlib.sha256()
    digest.update(src.read_bytes())
    digest.update(rust_text.encode("utf-8"))
    digest.update(__version__.encode("utf-8"))
    h = digest.hexdigest()[:12]
    stem = _safe_stem(src.stem)
    rust_path = cache / f"{stem}-{h}.rs"
    if not rust_path.exists() or rust_path.read_text(encoding="utf-8", errors="replace") != rust_text:
        tmp = rust_path.with_suffix(".rs.tmp")
        tmp.write_text(rust_text, encoding="utf-8")
        os.replace(tmp, rust_path)
    emit_path = getattr(args, "emit_rust", None)
    if emit_path:
        ep = Path(emit_path)
        ep.parent.mkdir(parents=True, exist_ok=True)
        ep.write_text(rust_text, encoding="utf-8")

    try:
        rlib, deps = _runtime_artifacts(args)
        rustc = _find_rustc()
    except Exception as exc:
        sys.stderr.write(f"error: {exc}\n")
        return 1
    out.parent.mkdir(parents=True, exist_ok=True)
    opt = str(getattr(args, "opt_level", 0))
    if isinstance(deps, (str, Path)):
        deps = [deps]
    cmd = [
        rustc, "--edition=2021", "--crate-name", f"rs7_{stem.replace('-', '_')}",
        str(rust_path), "-o", str(out),
        "--extern", f"rs7_runtime={rlib}",
    ]
    for d in deps:
        cmd += ["-L", f"dependency={d}"]
    cmd += [
        "-C", f"opt-level={opt}",
        "--color=never",
    ]
    run_env = None
    # Large generated files dominate compile time in rustc's
    # single-threaded frontend; use the parallel frontend when the
    # toolchain supports it (probed, with graceful fallback).
    if rust_text.count("\n") > 30000 and _rustc_supports_jobs_frontend(rustc):
        jobs = max(2, min(4, (os.cpu_count() or 4) // 4))
        cmd += ["-Z", "unstable-options", f"--jobs-frontend={jobs}"]
        run_env = dict(os.environ)
        run_env["RUSTC_BOOTSTRAP"] = "1"
    res = subprocess.run(cmd, text=True, capture_output=True, env=run_env)
    if res.returncode != 0:
        sys.stderr.write(res.stdout)
        sys.stderr.write(res.stderr)
        sys.stderr.write(f"\n[rs7c] rustc failed for generated file: {rust_path}\n")
        return 1
    return 0


def cmd_build(args) -> int:
    src = Path(args.source)
    default_ext = ".exe" if os.name == "nt" else ""
    out = Path(args.output) if args.output else Path.cwd() / (src.stem + default_ext)
    rc = _build(args, out)
    if rc == 0 and not args.quiet:
        print(str(out))
    return rc


def cmd_run(args) -> int:
    src = Path(args.source)
    if not src.exists():
        sys.stderr.write(f"error: source file not found: {src}\n")
        return 1
    cache = Path(args.cache_dir) if getattr(args, "cache_dir", None) else Path(tempfile.gettempdir()) / "rs7c-cache"
    cache.mkdir(parents=True, exist_ok=True)
    ext = ".exe" if os.name == "nt" else ""
    out = Path(args.output) if getattr(args, "output", None) else cache / f"run-{_safe_stem(src.stem)}-{os.getpid()}{ext}"
    rc = _build(args, out)
    if rc != 0:
        return rc
    run_args = list(args.args)
    if run_args and run_args[0] == "--":
        run_args = run_args[1:]
    try:
        env = dict(os.environ)
        env["RS7_PROGRAM_DIR"] = str(src.resolve().parent)
        proc = subprocess.run([str(out)] + run_args, env=env)
        return proc.returncode if proc.returncode >= 0 else 1
    finally:
        if not getattr(args, "keep", False):
            try:
                out.unlink(missing_ok=True)
            except OSError:
                pass


def _add_common(p: argparse.ArgumentParser) -> None:
    p.add_argument("source", help="Seed7 source file (.sd7)")
    p.add_argument("-I", "--include", action="append", default=[], metavar="DIR", help="include search directory")
    p.add_argument("--lenient", action="store_true", help="emit UNKNOWN_BUILTIN calls instead of failing on unknown names")
    p.add_argument("--runtime-dir", default=None, help="directory containing the rs7_runtime crate")
    p.add_argument("--cache-dir", default=None, help="directory for generated Rust and cached artifacts")


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(prog="rs7c", description="Seed7 to Rust compiler")
    ap.add_argument("--version", action="version", version=f"rs7c {__version__}")
    sub = ap.add_subparsers(dest="command", required=True)

    b = sub.add_parser("build", help="compile a Seed7 program to a native executable")
    _add_common(b)
    b.add_argument("-o", "--output", default=None, help="output executable path")
    b.add_argument("--emit-rust", default=None, metavar="FILE", help="also write generated Rust to FILE")
    b.add_argument("-O", "--opt-level", default=0, choices=["0", "1", "2", "3", "s", "z"], help="rustc optimisation level")
    b.add_argument("-q", "--quiet", action="store_true")
    b.set_defaults(func=cmd_build)

    r = sub.add_parser("run", help="compile and run a Seed7 program")
    _add_common(r)
    r.add_argument("-o", "--output", default=None, help="executable path (default: cache)")
    r.add_argument("--keep", action="store_true", help="keep temporary executable")
    r.add_argument("args", nargs=argparse.REMAINDER, help="arguments passed to the Seed7 program (optionally after --)")
    r.set_defaults(func=cmd_run)

    e = sub.add_parser("emit", help="translate Seed7 to Rust without compiling")
    e.add_argument("source")
    e.add_argument("-I", "--include", action="append", default=[], metavar="DIR")
    e.add_argument("-o", "--output", default=None, help="output .rs path (default: <source>.rs; '-' for stdout)")
    e.add_argument("--lenient", action="store_true")
    e.set_defaults(func=cmd_emit)

    c = sub.add_parser("check", help="parse a Seed7 source file only")
    c.add_argument("source")
    c.add_argument("-I", "--include", action="append", default=[], metavar="DIR")
    c.set_defaults(func=cmd_check)
    return ap


def main(argv: list[str] | None = None) -> int:
    ap = build_parser()
    args = ap.parse_args(argv)
    try:
        return int(args.func(args))
    except BrokenPipeError:
        return 0
    except KeyboardInterrupt:
        return 130


if __name__ == "__main__":
    raise SystemExit(main())
