# rustySeed tools

Parallel corpus runner, corpus inventory, negative CLI tests and a
reference-output comparison harness for the `rs7c` Seed7-to-Rust compiler.

Everything in this directory is meant to be run **inside the `rustyseed-dev`
container**, with the repository mounted at `/work`:

```sh
wslc exec rustyseed-dev bash -lc 'python3 /work/tools/run_corpus.py --help'
```

| file | purpose |
|---|---|
| `run_corpus.py` | compile + run every selected `.sd7`, in parallel, with caching and JSON/Markdown reports |
| `inventory.py` | corpus statistics (counts, categories, includes, declarations, keywords, operators, unresolved calls, features) |
| `check_negative.py` | invalid mini-programs must be rejected with nonzero exit + `file:line:col` |
| `compare_reference.py` | stdout of rs7c-built executables vs the reference `s7` interpreter (banner stripped) |
| `tests/` | unit/e2e tests driven by fake compilers/interpreters (no real rustc needed) |
| `reports/` | generated reports (`inventory.*` are committed/refreshable; other reports are written here by default) |
| `build/` | scratch: workdirs, caches, logs, test temp dirs (safe to delete) |

Contents:

<!-- toc -->
- [run_corpus.py](#run_corpuspy--parallel-end-to-end-corpus-runner)
- [inventory.py](#inventorypy--corpus-statistics)
- [check_negative.py](#check_negativepy--negative-tests)
- [compare_reference.py](#compare_referencepy--reference-output-comparison)
- [Tests](#tests)
- [Assumptions about the rs7c CLI](#assumptions-about-the-rs7c-cli)

## run_corpus.py -- parallel end-to-end corpus runner

For each selected source it runs

```sh
<rs7c> build <src> -o <workdir>/bin/<unique-exe> --cache-dir <workdir>/cache -I <dir>... [<extra args...>...]
<exe>            # cwd = source directory, stdin = /dev/null, per-program timeout
```

and classifies the outcome.  A program **passes** iff the compiler exits 0,
produces an executable, the executable exits 0, and -- for the `algorithms`
corpus -- some stdout line starts with `PASS ` (the `--pass-line auto|yes|no`
flag overrides this; auto = yes for algorithms, no otherwise).

```sh
# whole algorithms corpus, 16 workers (default), reports to reports/
python3 /work/tools/run_corpus.py --corpus algorithms -j 16

# skip the 4 live-network programs (reported as `skipped`, not failures)
python3 /work/tools/run_corpus.py --corpus algorithms --exclude-network

# a slice, during development
python3 /work/tools/run_corpus.py --corpus algorithms --filter maths/fib --limit 5
python3 /work/tools/run_corpus.py --corpus official --filter chkint

# arbitrary files/directories (spaces in paths are fine); no PASS line required
python3 /work/tools/run_corpus.py --corpus files --paths "/some dir/my prog.sd7" /work/references/seed7/prg/hello.sd7

# just list what would run
python3 /work/tools/run_corpus.py --corpus algorithms --exclude-network --filter file_transfer --list

# resume after an interruption / rerun only failures
python3 /work/tools/run_corpus.py --corpus algorithms            # second run is mostly cached
python3 /work/tools/run_corpus.py --corpus algorithms --rerun-failed
```

CLI (`--help` for the full list):

| flag | meaning |
|---|---|
| `--corpus algorithms\|official\|files` | required; roots are `references/TheAlgorithms-Seed7`, `references/seed7/prg`, or `--paths` |
| `--paths P...` | override corpus root(s); for `files`: `.sd7` files or directories (recursive) |
| `-j, --jobs N` | parallel workers (default 16) |
| `--filter SUBSTR` | keep sources whose relative id contains SUBSTR |
| `--limit N` | at most N sources after sorting |
| `--timeout S` | run timeout per program (default 30) |
| `--compile-timeout S` | rs7c timeout per program (default 60) |
| `--rs7c CMD` | compiler command, shlex-split (default `python3 -m rs7c`) |
| `-I DIR` | extra include dir for `rs7c build` (repeatable); algorithms also gets `-I references/TheAlgorithms-Seed7/lib` first, unless `--no-default-include` |
| `--extra-arg ARG` | extra token(s) appended to every `rs7c build`; repeatable, each value shlex-split. Both `--extra-arg --lenient` and `--extra-arg=--lenient` work, multi-token values must be one shell argument: `--extra-arg "-I /some dir"` |
| `--exclude-network` | skip `file_transfer/send_file`, `file_transfer/receive_file`, `web_programming/crawl_google_results`, `web_programming/instagram_video` (reported `skipped`) |
| `--workdir DIR` | cache/logs/binaries/results-cache (default `build/corpus`) |
| `--report-json/--report-md` | report paths (default `reports/corpus-<corpus>.json/.md`); `--no-report` disables |
| `--rerun-failed` | ignore cached non-pass results |
| `--no-cache` | ignore the cache for this run |
| `--pass-line auto\|yes\|no` | require a `PASS ` stdout line (see above) |
| `--keep-exe/--keep-logs` | keep built executables / logs of passing programs |
| `--list`, `-q` | list selected ids and exit; quiet (summary only) |

Statuses: `pass`, `compile_error`, `compile_timeout`, `runtime_error`,
`crash` (killed by a signal), `timeout`, `no_pass_line`, `cli_missing`,
`internal_error`, `not_run` (interrupted), `skipped` (network exclusion).
Each result records exit code, compile/run seconds, a message, and the tails
(4 KB) of the compiler log, stdout and stderr.  The JSON report groups counts
by category; the Markdown report has status counts, a per-category table and
per-status failure tables.  `pass_rate` is computed over *attempted*
programs (selected minus skipped).

Caching/resume: results are stored in `<workdir>/results-cache.json` keyed by
absolute path with a key of source mtime+size, the rs7c command, `--extra-arg`
values, include dirs and timeouts.  Re-running reuses passing *and* failing
results; `--rerun-failed` redoes only non-pass entries, and editing a source
invalidates its entry.  `skipped` (network) results are never cached and
never invoke the compiler.  Progress is one concise line per program
(`[n/total] status ...`), flushing cache every 50 completions and on exit;
Ctrl-C writes partial reports.

Environment: when `--rs7c` is the module form (`python3 -m rs7c`), the runner
prepends `/work/compiler` to `PYTHONPATH` (preserving any existing value,
idempotently); for a path-form compiler (e.g. `/work/rs7c`) `PYTHONPATH` is
left untouched.  A preflight `rs7c --help` distinguishes a missing CLI
(reported as `cli_missing` for every non-cached source) from per-program
compile errors.

Exit codes: `0` all attempted programs passed, `1` at least one failure,
`2` usage error or CLI unavailable, `130` interrupted.

## inventory.py -- corpus statistics

```sh
python3 /work/tools/inventory.py                 # writes reports/inventory.{json,md}
python3 /work/tools/inventory.py --out-dir /tmp/inv
```

It scans both corpora (algorithms: 1,298 files; official: 129 files -- several `prg` files
are huge generated test programs, e.g. `chkint.sd7` with ~42k lines, and
they dominate raw keyword/operator counts; per-corpus splits are included) and reports: per-corpus/per-category file, line and code-line
counts; include frequency (both `$ include "x";` and bare `include "x";`
forms); keyword and operator-run frequency, globally and per corpus;
declaration counts (`const func/proc/type`, forwards, operator decls);
type-declaration kinds and type names; feature presence (new struct, hash,
case, bigInteger, slices, `&:=`, ternary, params by mode, ...);
library-call names (declared in `lib/*.s7i`) versus *unresolved* call names
(neither declared in the same file nor in a library -- first place to look
for missing builtins/include helpers); and the largest files.

Method notes (important for reading the numbers):

* **Comments and strings are stripped before counting** (`strip_code`):
  nested `(* ... *)` and `#` comments, `"..."` strings (including `\"`
  escapes and backslash-newline continuations) and `'x'` char literals are
  blanked, preserving newlines.  Keywords/operators/calls/features therefore
  never come from comments or literal text.
* Includes are the exception: the filename lives inside a string, so a line
  is an include only if `include "..."` survives stripping, and the filename
  is then read from the raw line (a commented-out include is not counted).
* `socket`/`http` features additionally count files that include
  `socket.s7i` / `gethttp.s7i` / `gethttps.s7i`; `ref param` matches
  `ref <name>:` (not bare `ref:`).
* Declaration/call analysis is regex-based, not a parse: it is a frequency
  inventory for planning, not a type checker.  Expect a handful of false
  positives in the unresolved list (e.g. names defined by macros/templates in
  library files this regex cannot see).
* A full run takes ~30 s (the official corpus is ~317k lines).

Highlights of the current reports (`reports/inventory.md`, regenerated by
the command above): algorithms 1,298 files / 137,629 lines (115,432 code
lines), official 129 files / 316,831 lines (295,045 code lines); top includes
`seed7_05.s7i` (1,427 files), `test.s7i` (1,293), `array.s7i` (540),
`float.s7i` (401); 644 distinct library names are called; the most frequent
unresolved call names are `conv` (166 sites / 8 files), `ceilDiv` (114/1),
`parse` (38/5) and `range` (12/9).

## check_negative.py -- negative tests

Writes 13 tiny programs (12 invalid + 1 valid control) to a temp dir (or
`--workdir`) and checks the CLI's diagnostics:

```sh
python3 /work/tools/check_negative.py                      # auto mode: check if available
python3 /work/tools/check_negative.py --mode build         # exercise `rs7c build`
python3 /work/tools/check_negative.py --filter bad --workdir /work/tools/build/neg
python3 /work/tools/check_negative.py --rs7c "/work/rs7c" --strict
```

* Invalid cases (missing expression/paren, stray literal, garbage top-level
  token, unterminated string/comment/char literal, missing `end if`, bad
  decls, ...): **pass** iff exit != 0 *and* output contains
  `<name>.sd7:<line>:<col>`.  The full set currently passes against the real
  `rs7c check`.
* `--mode auto` (default) uses `check` when `rs7c --help` lists it, else
  `build`.  The valid control is only asserted in check mode; in build mode
  it is `skipped` (a build would also need the backend/rustc).
* Missing/unimportable CLI (or a `--help` without the requested subcommand):
  every case is `skipped`, exit `0` -- or `2` with `--strict`.
* Other flags mirror run_corpus: `--rs7c`, `--extra-arg` (inserted after the
  subcommand), `--timeout`, `-j`, `--filter`, `--report-json/--report-md`
  (default `reports/check-negative.*`), `--no-report`, `-q`.
  Exit: `0` ok, `1` a case failed/timed out, `2` usage/missing CLI (strict).

## compare_reference.py -- reference-output comparison

Builds each selected official example with rs7c, runs it, and compares its
stdout with the reference interpreter `/tmp/seed7ref/bin/s7` (first line
stripped iff it starts with `SEED7 INTERPRETER`; CRLF normalised to LF).

```sh
python3 /work/tools/compare_reference.py                              # default set of 8
python3 /work/tools/compare_reference.py --programs hello fib roman
python3 /work/tools/compare_reference.py --programs gcd tak          # opt-in, see cautions
python3 /work/tools/compare_reference.py --baseline-dir /work/reports/ref_official --programs hello fib
python3 /work/tools/compare_reference.py --list
```

Default set -- `hello fib celsius hanoi roman printpi1 printpi2 printpi3` --
was verified to be fast and deterministic under `s7` with stdin `/dev/null`.
Explicitly selectable but **not** default, with a caution note in the report:
`gcd` (RNG-seeded output, differs run to run), `tak` (prints wall-clock
timestamps/durations), `spigotpi` (very slow in the interpreter), `prime`
(real-keyboard polling, fails with `/dev/null` stdin), `clock`/`pairs`/`echo`
(interactive/stdin-driven), `fannkuch` (timed out in the stored baseline).

`--baseline-dir DIR` compares against stored `<stem>.out` files (e.g.
`/work/reports/ref_official/*.out`, which contain no banner) instead of
running `s7` -- useful when the interpreter is unavailable.  Statuses:
`pass`, `mismatch` (with the first differing line recorded), `compile_error`,
`compile_timeout`, `reference_error`, `reference_missing`, `cli_missing`,
`timeout`, `missing_source`, `internal_error`.  Reports (default
`reports/compare-reference.*`) record both exit codes, timings, stdout sizes
and SHA-256 of the normalised streams, plus output tails -- only stdout is
compared.  Flags: `--programs`, `--official-root`, `--reference CMD`,
`--baseline-dir`, `--rs7c`, `-I/--include`, `--extra-arg`, `--workdir`
(default `build/compare-reference`), `--timeout/--compile-timeout`, `-j`,
`--filter`, `--ignore-trailing-ws`, `--keep-exe`, `--report-*`, `--list`, `-q`.
Exit: `0` all matched, `1` any mismatch/failure, `2` usage error or a tool
missing (per-program `cli_missing`/`reference_missing`), `130` interrupted.

## Tests

```sh
python3 -m unittest -v /work/tools/tests/test_run_corpus.py
python3 -m unittest -v /work/tools/tests/test_inventory.py /work/tools/tests/test_check_negative.py /work/tools/tests/test_compare_reference.py
# or everything at once:
python3 -m unittest discover -s /work/tools/tests -v
```

The tests never need the real compiler: `tests/fake_rs7c.py` (builds tiny
executables whose behaviour is selected by markers in the source: compile
fail/sleep/no-exe, run exit/crash/sleep/no-PASS, CRLF, huge output),
`tests/fake_rs7c_check.py` (check/build diagnostics for check_negative),
`tests/fake_s7.py` + `tests/fake_rs7c_compare.py` (banner + plain-text
"expected stdout" sources for compare_reference).  They cover discovery
(including paths with spaces and dedup), status classification, cache
resume/`--rerun-failed`/invalidation, `--exclude-network`, `--extra-arg`,
CLI-missing handling, comment/string stripping, include counting,
negative-case handling (incl. build mode and `--strict`), and reference
comparison (match, mismatch/first-diff, compile/reference errors,
baseline-dir mode).

## Assumptions about the rs7c CLI

The tools assume exactly the CLI contract in `docs/BACKEND_SPEC.md` / `PLAN.md`:

* `rs7c build <src> -o <exe> --cache-dir <dir> [-I <dir>]...` writes an
  executable at the `-o` path (no extension assumed) or exits nonzero with
  diagnostics on stdout/stderr; top-level `rs7c --help` exits 0 and lists the
  subcommands.  `check` is used opportunistically (check_negative
  `--mode auto`); nothing else about `check`'s output is assumed except that
  a well-formed program exits 0.
* Parse/diagnostic errors look like `<path>:<line>:<col>: error: <msg>`
  (check_negative's pass criterion).  A nonzero exit *without* a location is
  reported as a (diagnosability) failure, not silently accepted.
* The module form needs `PYTHONPATH` to contain `/work/compiler` -- the tools
  set that themselves for `-m rs7c` and otherwise leave the environment alone.
* Programs are run non-interactively: stdin is `/dev/null`, cwd is the
  source's directory (so relative data files resolve), and a timeout kills
  the whole process group.  Interactive/keyboard/network programs are
  therefore expected to fail, time out, or be excluded (`--exclude-network`,
  compare_reference cautions) rather than being given input/permission.
* The compiler resolves Seed7 standard-library includes itself; the tools
  only pass `-I` for the algorithms corpus `lib/` (non-stdlib helpers) and
  for whatever the user adds explicitly.
