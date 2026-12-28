# RustySeed — a Seed7 → Rust compiler (rs7c)

`rs7c` compiles programs written in the [Seed7](https://seed7.net)
programming language into native executables. It works by translating Seed7
source code to Rust and then compiling the generated Rust with `rustc`,
instead of translating Seed7 to C like the original Seed7 compiler.

```
foo.sd7 ──rs7c (Python frontend + backend)──► foo.rs ──rustc + rs7_runtime──► native executable
```

## About this project

- **Goal.** Explore how far a Seed7 program can be compiled to idiomatic
  Rust programs backed by a small Rust runtime library, and measure the
  result against the two public Seed7 corpora (the official Seed7
  distribution examples and TheAlgorithms-Seed7).
- **AI-generated research project.** This codebase was produced with AI
  coding assistance as an experimental/research project. It is a work in
  progress, not a production compiler release. Expect rough edges, semantic
  approximations in less-tested corners of the language, and changing
  interfaces. Contributions and corrections are welcome.
- **No affiliation.** This project is not affiliated with the Seed7 project
  or with TheAlgorithms. Seed7 is a programming language by Thomas Mertes;
  see <https://seed7.net> for the language, its compiler, and its license.

## Scope and status

Implemented:

- Seed7 core language: declarations (`const`/`var`/`type`), functions and
  procedures with overloading, structs (including sub-structs), arrays,
  hashes, sets/bitsets, enums, all loop forms (`for … to/downto`, `until`,
  container iteration), `case`/`when`/`otherwise`, blocks with exceptions
  (`raise`, `catch … :` handlers), parameter modes (`in`, `inout`, `out`,
  `ref`, call-by-name thunks), user-defined operators, actions, and the
  usual expression/statement forms.
- A Rust runtime crate (`runtime/`, crate name `rs7_runtime`) implementing
  Seed7 value semantics: arbitrary-precision integers/rationals, complex
  numbers, `bin16`/`bin32`/`bin64`, strings, arrays, hashes, sets, files
  (including string files and closed-file error semantics), sockets/HTTP,
  crypto digests, time/duration values, HTML entities, and a large part of
  the Seed7 standard library surface used by the test corpora.
- A command-line driver (`rs7c`) with `build`, `run`, `emit`, and `check`
  subcommands, plus corpus tooling under `tools/`.

Verification status at the time of writing (see `reports/`):

- **TheAlgorithms-Seed7:** all 1,298 programs in the corpus are verified to
  compile and run (1,293 pass + byte-identical quine offline, 4 network
  programs against local fixtures; latest rerun without network
  exclusion: 1,292 pass in-runner, the remaining failures being the
  network programs and one load-dependent timeout that passes
  standalone). Includes the COW interpreter (`PASS cow (23 checks)`).
  The corpus itself is not shipped in this repository; clone
  it separately (see "Test corpora" below) to reproduce.
- **Official Seed7 `prg` examples:** 59–108 of 129 examples pass in the
  headless corpus runner depending on host load (108 in the latest
  `--no-cache` local run with 0 compile_timeouts, including a simulated
  quit key for keyboard programs; a three-host sharded run scored 59
  with 9 compile_timeouts — the large `chk*` compiles flip between pass
  and compile-timeout depending on machine load). 27 of the 28 `chk*`
  self-test suites pass in the runner (exit 0), including `chkjson`,
  `chkdecl`, `chkhsh`, `chkbst` and `chkbig` with 0 diagnostics, and
  `chkerr` whose Rust `parseStri` diagnostics engine covers all error
  groups; a few still print diagnostics for known approximations
  (native signed 32-bit `char` storage).
  Remaining gaps: `chkbig`'s ~47 s runtime vs the 45 s runner limit
  and interactive GUI programs that loop headlessly. (`s7c` itself
  now compiles and runs; using it to actually compile further
  programs still needs its `parseFile` action.)
  see `reports/REMAINING_WORK.md`.
- GUI/window, database-engine, and interactive programs cannot meaningfully
  run in a headless CI/container environment and are stubbed or excluded.

The compiler is therefore best described as **complete for the
TheAlgorithms-Seed7 corpus and a large, growing subset of the official
examples**, not as a finished, 100%-compatible Seed7 compiler.

## Repository layout

| Path | Purpose |
|---|---|
| `compiler/rs7c/frontend/` | Seed7 lexer, parser, AST, include loader (Python) |
| `compiler/rs7c/backend/` | AST → Rust code generator (Python), incl. a stub runtime for backend tests |
| `compiler/rs7c/cli.py` | `rs7c` command-line driver (`build`, `run`, `emit`, `check`) |
| `runtime/` | `rs7_runtime`, the Rust runtime crate |
| `tools/` | parallel corpus runner, corpus inventory, negative CLI tests, reference-output comparison |
| `scripts/` | smoke tests, quine test, network fixtures, `run_all_checks.sh` |
| `examples/` | small self-contained sample programs used by CI |
| `docs/` | architecture contracts (`AST_SPEC.md`, `RUNTIME_API.md`, `BACKEND_SPEC.md`) |
| `reports/` | compatibility reports (`FINAL_REPORT.md`, `REMAINING_WORK.md`, JSON/Markdown corpus results) |
| `PLAN.md` | original engineering plan and milestones |
| `rs7c`, `rs7c.cmd` | launchers (Linux/macOS/WSL and Windows) |

## Prerequisites

- Python 3.11+
- Rust stable toolchain (`cargo` and `rustc` on `PATH`; the launcher also
  adds `/usr/local/cargo/bin` when present, e.g. in the official Rust
  containers)
- No other dependencies: the frontend/backend are pure Python, and the
  runtime crate only depends on crates.io packages declared in
  `runtime/Cargo.toml`.

## Building and running

Build the runtime crate once (optional; `rs7c` builds it on demand through
Cargo when compiling a program):

```bash
cd runtime && cargo build --release
```

Compile and run a Seed7 program:

```bash
./rs7c run examples/hello.sd7
./rs7c run examples/fib.sd7
./rs7c build examples/bubble_sort.sd7 -o bubble_sort
./bubble_sort
```

Other subcommands:

```bash
./rs7c emit examples/fib.sd7 -o fib.rs     # only generate Rust source
./rs7c check examples/fib.sd7              # parse + codegen check, no rustc
./rs7c run --cache-dir /tmp/rs7cache examples/hello.sd7   # reuse cached builds
```

On Windows, use `rs7c.cmd` instead of `./rs7c`.

The generated program is a single Rust file that depends on the
`rs7_runtime` crate located next to the launcher (`runtime/`); Cargo
handles the dependency. Compilation results are cached by source hash in
`--cache-dir` (default: a `.rs7cache` directory) so repeated runs are fast.

## Tests

```bash
# Frontend unit tests (parser/lexer) and backend codegen tests
PYTHONPATH=compiler python3 -m unittest discover -s compiler/rs7c/frontend/tests
PYTHONPATH=compiler python3 -m unittest discover -s compiler/rs7c/backend/tests

# Runtime crate tests
cd runtime && cargo test

# End-to-end smoke tests (compile + run the bundled examples)
./scripts/smoke.sh            # needs the external corpora under references/
./scripts/test_quine.sh
```

`scripts/smoke.sh` expects the external corpora (next section). For a
corpus-free check, compile the programs in `examples/` directly:

```bash
./rs7c run examples/hello.sd7
./rs7c run examples/fib.sd7
./rs7c run examples/bubble_sort.sd7
```

### Test corpora (not included)

The full compatibility corpora are external checkouts and are **not**
part of this repository (they have their own licenses and histories):

- Seed7 distribution (`prg/` examples and `lib/`): <https://seed7.net>
- TheAlgorithms-Seed7: <https://github.com/TheAlgorithms/Seed7>

Place them under `references/seed7` and `references/TheAlgorithms-Seed7`
to run the full corpus checks:

```bash
python3 tools/run_corpus.py --corpus official --rs7c "$PWD/rs7c" -j 4 \
    --timeout 45 --compile-timeout 180 \
    --report-json reports/official.json --report-md reports/official.md
python3 tools/run_corpus.py --corpus algorithms --exclude-network -j 16 --timeout 120
```

The frontend corpus test (`test_corpus.py`) automatically skips when the
TheAlgorithms-Seed7 checkout is absent, which is how CI runs without it.

## Continuous integration / delivery

GitHub Actions workflows live in `.github/workflows/`:

- **CI** (`.github/workflows/ci.yml`) runs on every push and pull request:
  frontend tests, backend tests (against the stub runtime), runtime
  `cargo test`, and compile+run smoke checks of the bundled `examples/`.
- **Release** (`.github/workflows/release.yml`) runs on version tags
  (`v*`): it builds the runtime in release mode and publishes a GitHub
  Release containing a source bundle (compiler, runtime, launchers,
  examples, docs) so the project can be built from the release artifact
  without a Git checkout.

## Extending the compiler

### Adding a runtime builtin (most common task)

1. Implement the semantics in `runtime/src/builtins.rs` (register the name
   in the `call_builtin` dispatch; use the helpers there for argument
   handling, e.g. `val`, `need_args`, `get_file`).
2. If the builtin needs new value/file operations, add them to
   `runtime/src/ops.rs`, `runtime/src/cells.rs`, or `runtime/src/io.rs`
   and export them (`runtime/src/lib.rs` re-exports these modules).
3. If generated code should call the builtin directly, add the name to the
   backend's builtin handling in `compiler/rs7c/backend/codegen.py`
   (and to `_SAFE_BUILTIN_RET` if its result type should be inferred).
4. Add a stub to `compiler/rs7c/backend/tests/stub_runtime.rs` so backend
   tests keep compiling generated code against the stub.
5. Verify: `cargo test` in `runtime/`, backend tests, and a small program
   through `./rs7c run`.

### Adding a language feature

1. **Frontend:** extend the lexer/parser/AST in
   `compiler/rs7c/frontend/` (`lexer.py`, `parser.py`, `ast.py`) following
   the contracts in `docs/AST_SPEC.md`. Add parser tests in
   `compiler/rs7c/frontend/tests/test_frontend.py`.
2. **Backend:** lower the new AST node to Rust in
   `compiler/rs7c/backend/codegen.py` following `docs/BACKEND_SPEC.md`;
   keep the emitted code within the runtime API described in
   `docs/RUNTIME_API.md`. Add codegen tests in
   `compiler/rs7c/backend/tests/test_codegen.py` (plus stub-runtime support
   if you emit new runtime calls).
3. **Runtime:** implement any new value semantics in `runtime/src/`.
4. Run the full test layers above, then re-run the official corpus and
   update `reports/` with the new counts.

### Working conventions

- Keep the frontend free of Rust specifics and the backend free of parsing
  concerns; the AST is the contract between them.
- Generated Rust must compile with `rustc` against `rs7_runtime` only —
  programs are single-file translations, so avoid inventing new crates.
- Prefer honest diagnostics: if a construct is not yet supported, fail
  with a clear `rs7c` error instead of silently generating wrong code.
- After runtime or backend changes, re-run the regression set: runtime
  tests, frontend/backend tests, `scripts/smoke.sh`, the quine test, and
  the COW interpreter check.

## License

GPL-2.0-or-later for RustySeed as a whole; the `rs7_runtime` library in
`runtime/` is additionally available under LGPL-2.1-or-later. See
`LICENSE` and the full texts in `LICENSES/`. The external Seed7 and
TheAlgorithms-Seed7 corpora are not included and remain under their
upstream licenses.
