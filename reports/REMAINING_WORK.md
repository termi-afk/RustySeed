# Remaining work to reach full official Seed7 coverage

Current verified state (2026-12-24, latest official run):

- TheAlgorithms-Seed7: 1,298/1,298 verified (1,293 pass + quine
  byte-identical offline, 4 network programs via fixtures; latest
  rerun including network programs at `-j 4`/`--timeout 45`: 1,292
  pass, failures = 4 network programs + quine `no_pass_line` +
  `problem_068` load timeout, which passes standalone in 47 s).
- Official `references/seed7/prg`: **108 passed** (latest `--no-cache`
  local run, with simulated quit-key `RS7_QUIT_KEY=q`), 2 compile
  errors (the intentionally invalid `err`/`syntaxhl` inputs),
  0 compile timeouts, 2 runtime errors (`nicoma`/`queen`:
  RANGE_ERROR on numeric input at EOF), 17 timeouts (of 129).
  Earlier runs scored 103, 102, 101, 100, 99, 97, 95, 94, 93, 85, 83, 77, 70, 69
  (final35/final37), 63 under load (final36, 8 compile timeouts) and 59
  in a three-host sharded Docker run (9 compile timeouts) —
  pass/compile-timeout for the large `chk*` suites and near-limit
  runtimes (`chkbig` ~47 s, `fannkuch`, `calc7`, `raytrace` ~260 s
  standalone) are load-dependent.
- `chk*` suites: 27/28 pass in the latest runner run. `chk_all` times
  out by design (passes standalone through the reference toolchain;
  reference `s7`/`s7c` built from the bundled C sources, all 24 suites
  okay). `chkbig` passed in the latest run (~47 s standalone vs the
  45 s limit under load). `chkint` compiles within the limit
  (statement chunking + parallel frontend; ~100 s standalone, 154 s
  in-runner) and exits 0, with one `ord(char)` diagnostic group
  mismatching from the 32-bit `char` sentinel limitation. `chkerr`
  passes with its Rust `parseStri` diagnostics engine now covering
  all groups (scanner, include, declarations, literals,
  expected-errors, declaration, syntax, semantic and Unicode;
  verified standalone: all groups reported correctly, 0 `***` lines).
  Compile errors left: `dnafight` (missing data file),
  `err`/`syntaxhl` (intentionally invalid), `s7c` (missing
  `comp/config.s7i`). `mahjong`/`mirror`/`ms` now compile and stop at
  headless GUI calls.
- All tests: frontend 35, backend 16, runtime 13, tools 61, negative 13/13, compare-reference 8/8.

## Work package A — Native signed 32-bit char/string semantics

Seed7 `char` is a signed 32-bit integer (`-2147483648 .. 2147483647`); strings are sequences
of such characters and may contain arbitrary 32-bit values.

Current approximation:
- `Value::Char(char)` holds Unicode scalars.
- `char(n)` for `n` outside Unicode returns `Value::Int(n)` as a sentinel; `ord()` round-trips.
- String literals with numeric escapes above `U+10FFFF` use the `U+FFFE` sentinel.
- File APIs reject `U+10FFFF`/`U+FFFE` names with `RANGE_ERROR`.

Needed:
1. Change `Value::Char` to `i32` (or a dedicated `SeedChar(i32)`) and `Value::Str` storage to
   `Vec<i32>` (or keep `String` fast path plus an overflow representation).
2. Update lexer/parser char/string literals to preserve full signed 32-bit numeric escapes
   (remove `U+FFFE` sentinel ambiguity).
3. Update every runtime char/string builtin: `char`, `ord`, `str`, `literal`, `c_literal`,
   `succ`, `pred`, `upper`, `lower`, `trim`, `replace`, `split`, `join`, `stri`, indexing,
   slices, comparisons, `width`, `isLetter`/`isDigit`/etc., string multiplication,
   conversions to/from UTF-8, file names, html entities, crypto.
4. Remove sentinel diagnostics in `chkchr` and `chkovf`; then complete `chkstr`, `chkint`,
   `chkfil`, `chkchr`, `chkovf` suites.

Affected passing-with-diagnostics: `chkchr.sd7` (13 diagnostics), `chkovf.sd7` (2 diagnostics).

## Work package B — Nested declarations and generic templates

Blocked suites: `chkarr`, `chkbig`, `chkbin`, `chkdb`, `chkenum`, `chkfil`, `chkflt`,
`chkhsh`, `chkidx`, `chkint`, `chkjson`, `chkset`, `chkstr`, `chktime`, `chktoml`, `wiz`
(~11 compile-group `unexpected keyword in statement (found 'const')` + `chkdecl`).

Representative pattern (`chkfil.sd7`):

```seed7
const proc: DECLARE_RAISES_RANGE_ERROR (in type: aType) is func
  begin
    const func boolean: raisesRangeError (in func aType: expression) is func
      result var boolean: raisesRangeError is FALSE;
      local var aType: exprResult is aType.value;
      begin
        block exprResult := expression;
        exception catch RANGE_ERROR: raisesRangeError := TRUE;
        end block;
      end func;
  end func;

DECLARE_RAISES_RANGE_ERROR(string);
DECLARE_RAISES_RANGE_ERROR(integer);
```

Needed:
1. Parser: accept `const`/`var`/`const func`/`const proc` declarations inside `begin`
   blocks and inside `local` sections (nested functions, mutual recursion).
2. Template expansion: top-level `proc NAME(in type: T)` declarations + calls
   `NAME(actualType)` instantiate a copy with `T` substituted in param/result/local types,
   `T.value`, conversions (`T conv ...`), and function-signature type params
   (`in func T: expression`).
3. Backend: nested function declarations can be hoisted to top-level unique functions with
   captured outer locals passed as extra cells (lexical closures), or implemented as Rust
   closures where recursion is absent.
4. Overload dispatch for generated helpers (`raisesRangeError` / `raisesOverflowError`)
   must select by call-by-name expression result type, not eager value evaluation.

## Work package C — Action/custom-operator declarations

Blocked suites/examples: `chkbst`, `tet`, `tetg`, `rever`, `snake`, `mahjong`, `klondike`,
`planets`, `wator`, `pac`, `mirror`, `ms`, `syntaxhl`.

Needed:
- Parser: declarations of the form
  `const proc: (inout T: a) OP (ref T: b) is action "ACTION_NAME";`
  and `const func T: (in ...: x) OP (...) is action "...";`.
- Backend/runtime: map/register custom operators for user types; `is action` bodies resolved
  to runtime builtin names or explicit Rust implementations (e.g. `BST_APPEND`).
- Enum literals and enum operations (`new enum`, `enumlit`, `succ`/`pred`/`ord`/`conv`).
- Sub-struct/interface/class inheritance forms (`sub base struct`, `interface`, `class`,
  `DYNAMIC` dispatch).
- 32-bit char literal `'\2147483647;'` as direct `v_int` / native char value.

## Work package D — Runtime/stdlib platform shims

Reference-runnable remaining `chk*` suites:
- `chkbitdata`: `bitdata.s7i` (`lsbInBitStream`, `openLsbInBitStream`, `getBit(s)`,
  `peekBits`, `skipBits`, `gets`, `eof`, `close`, `getHuffmanSymbol`, ...).
- `chkscan`: `scanstri.s7i` + `scanfile.s7i` (`initScan`, `bufferChar`, `getDigits`,
  `getHexDigits`, `getInteger`, `getLetters`, `getLine`, `getName`, `getNonDigits`,
  `getNumber`, `getQuotedText`, `getSimpleStringLiteral`, `getWhiteSpace`, `getWord`,
  `getXmlTagHeadOrContent`, `skipLine`, `skipSpace`, `skipSpaceOrTab`, `skipWhiteSpace`).
- `chkerr`: done — the Rust `parseStri` diagnostics engine in
  `runtime/src/parse_diag.rs` now reports all `chkerr` groups correctly
  (the COW wrapper in `runtime/src/cow.rs` additionally handles
  `execute` for COW programs).
- `chkcmd`, `chkfil`: full `osfiles`/shell/process APIs (`makeDir`, `removeDir`, `chdir`,
  `copyFile`, `moveFile`, `removeTree`, `readDir`, file attributes, timestamps, pipes).
- `s7c.sd7`: self-hosting Seed7 compiler (requires full language + runtime + C compiler
  toolchain); genuinely outside a Rust code generator's scope without a Seed7→C bootstrap.

## Non-runnable / platform-only categories

- GUI/draw/window programs (`screen`, `openWindow`, `PRIMITIVE_WINDOW`, `cursor`,
  `set_gtk_logging`, `gtk_start`, ...) cannot run in headless containers; Gtk-server stubs
  only allow usage/error paths.
- Database programs (`db7`, `sql7` actual connections) need MySQL/SQLite/PostgreSQL/Oracle
  engines.
- Interactive games (`hamu`, `mind`, `queen`, `startrek`, `wumpus`, `rand`, `clock2`,
  `addup`, `wrinum` output size) time out with `/dev/null` stdin; reference interpreter
  behaves similarly.
- `spigotpi` emits digits indefinitely.
- `err.sd7` is intentionally invalid UTF-8; `syntaxhl.sd7` intentionally invalid escape;
  `s7c.sd7` needs generated `comp/config.s7i` C build configuration.

## Commands

```bash
wslc exec rustyseed-dev bash -lc 'cd /work && ./rs7c run references/seed7/prg/hello.sd7'
wslc exec rustyseed-dev bash -lc 'cd /work && python3 tools/run_corpus.py --corpus official --rs7c /work/rs7c -j 8 --timeout 45 --compile-timeout 180'
wslc exec rustyseed-dev bash -lc 'cd /work && python3 tools/run_corpus.py --corpus algorithms --exclude-network -j 16 --timeout 120'
```
