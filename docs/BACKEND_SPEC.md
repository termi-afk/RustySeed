# Backend / CLI contract

## Backend package (`compiler/rs7c/backend/`)

`__init__.py` exports:

```python
from .codegen import generate_rust, CodegenError
generate_rust(program: Program, *, source_name: str = "program", strict: bool = True) -> str
```

* Input: `frontend.Program` (see `docs/AST_SPEC.md`). Output: one complete Rust source
  file that compiles with `rustc --edition 2021` against `rs7_runtime` (`docs/RUNTIME_API.md`)
  and contains `fn main()`.
* The generated file starts with `#![allow(dead_code, unused_variables, unused_mut, unused_parens, non_snake_case, unused_imports, unreachable_code, clippy::all)]`
  and `use rs7_runtime::*;` so warnings do not drown errors. It must be valid Rust.
* Runtime library import may assume `extern crate rs7_runtime;` is passed via `--extern`
  (plain `use rs7_runtime::*;` is enough).
* `strict=True` raises `CodegenError(path/line/message)` for unsupported constructs;
  `strict=False` emits a runtime `UNKNOWN_BUILTIN`/`UNKNOWN_CONSTANT` call instead of
  failing so we can compile-check programs with platform stubs.

Required codegen behaviour (see PLAN.md §3 for full details):

1. Collect user types (`TypeDecl` alias chains, `new struct` fields + defaults, arrays,
   hashes, sets), user functions (merge `forward` with definition; skip pure forwards),
   globals/constants (`VarDecl` at top level). User code may declare same-named functions
   with different arity/types; handle arity dispatch and same-arity overloads (static type
   inference where easy, else runtime `matches_type` dispatcher).
2. Every generated user function is `fn uf_<encoded>_<n>(vm: &mut Vm, g: &mut Globals, ...) -> RtResult<Value>`
   or `RtResult<()>` for procs. Params:
   * `in`/`in var`/`val`: `cell_ro(arg)` / `cell_new(arg)` (in is read-only; in var local copy)
   * `inout`/`out`/`ref`: pass & bind the caller lvalue `Cell` directly (true alias; `out` may
     start as `cell_empty()` only if caller expression is not addressable).
   * Function-local `result` cell initialized from `result_init` (default value of
     `result_type` if no init; use constructor/default expression). `return expr` sets
     result cell with `set` and returns `Ok(read(...))`; `return;` returns `Ok(())`.
3. Statements:
   * `AssignStmt`: evaluate lvalue to a `Cell` (`Name` -> variable/param/global cell; `Field` ->
     `field_cell(&base_cell, name)`; `Index` -> `index_cell(&base_cell, idx)`), then
     `assign_op(&cell, op, rhs)?` (for `:=` could use `set`). For target expressions that are
     not addressable, CodegenError.
   * `AtAssignStmt`: lvalue cell for target; `at_assign(&cell, key, rhs)?`.
   * `IfStmt`, `WhileStmt`, `RepeatStmt`, `ForStmt` (all forms; numeric loop inclusive bound,
     direction, step, `until` pre-check; container loops use `iterate_values/keys/pairs`),
     `CaseStmt` (first matching `when` set contains expr; evaluate `when` set via normal
     expression evaluation, test with `op_bin("in", expr.clone(), set)?`), `BlockStmt`
     (run body in a closure-like block; on `Signal::Exn(name)` match catches or
     `otherwise`; unmatched propagate; `Exit` never caught), `ReturnStmt`, `RaiseStmt`
     (`Err(Signal::exn(name))`; exception expression usually `Name("RANGE_ERROR")`),
     `AssertStmt` (if false raise `ASSERTION_ERROR`), `ExprStmt` (evaluate call; ignore
     value), `NoopStmt`.
   * Expressions in boolean contexts use `as_bool(&v)?`.
   * Short-circuit `and`/`or`: must not evaluate RHS if LHS decides (Seed7 semantics); emit
     `if !as_bool(&lhs)? { v_bool(false) } else { rhs }` etc. Ternary `cond ? a : b`
     evaluates only chosen branch. `<&` is eager, normal binary.
   * Exceptions inside generated code use `?`; ensure every generated function returns
     `RtResult<...>`.
4. Expressions:
   * `Literal`: `v_int`, `v_bigint("...")`, `v_float`, `v_bool`, `v_char`, `v_string`.
   * `Name`: local/param/result/loop var -> `read(&cell)`; global -> `read(&g.g_<name>)`;
     otherwise unsuffixed names that are known zero-arg constants -> `const_value("name")?`;
     `RANGE_ERROR` etc. as values via `const_value`; unknown -> CodegenError or
     `call_builtin(vm, "name", vec![])`.
   * `Unary`/`Binary`: `op_un(op, val)?` / `op_bin(op, lhs, rhs)?` (except short-circuit
     and/or). Concatenation etc. all through ops.
   * `Ternary`: lazy branch selection.
   * `Call`: user function(s) first (dispatch), else `call_builtin(vm, "name", vec![args])?`.
     For each argument: if expression is addressable lvalue (`Name`, `Field`, `Index` on
     lvalue) pass `Arg::Cell(cell_expr)`, otherwise `Arg::Val(expr)` — the runtime builtin
     decides whether it mutates. User function calls pass by declared mode instead.
   * `Index`/`Slice`/`Field`: rvalue reads use `index_get(&eval(base), idx)?`,
     `slice_get(&eval(base), kind, ...)`, `field_get(&eval(base), "name")?`. Special case
     `Field(Name(t), "value")` where `t` is a known type -> default value expression:
     builtin types via `default_value("t")?`, user struct via generated `default_<Type>(vm, g)?`,
     user array/hash/set alias via appropriate empty constructors. Also `Field(Name(t),
     "first"/"last"/"EMPTY_HASH"/...)` may fall back to `const_value("t.first")?`.
   * `ArrayLit`: `make_array(start_expr_or_v_int(1), elems, elem_hint)?`.
   * `ArrayGen`: `array_gen_range(start, stop, value, elem_hint)?` or `array_gen_len(start, len, value, elem_hint)?`.
   * `SetLit`: `make_set(vec![...])?`; `RangeExpr` inside sets -> `make_set_range(a,b)?`.
   * `ArrayLit` may contain hash literal style? Not in corpus; optional.
5. User operator declarations (`FuncDecl.is_operator`): optional. If present and simple
   binary operator, generate operator dispatch functions; otherwise ignore with strict=False.
6. `main` wrapper: initialize globals in source order using `init_globals(vm) -> RtResult<Globals>`,
   run user `main` (proc, or func return ignored). Handle `Signal::Exit(code)` ->
   `std::process::exit(code)`, uncaught `Signal::Exn(name)` -> eprintln Seed7-style error and
   exit(1). If no user main, just init and Ok.
7. Name encoding: all Seed7 identifiers mapped to safe Rust identifiers with a deterministic
   injective encoding (`s7_<hex-or-sanitized>`); generated helper names use reserved prefix
   `rs7_`/`uf_` so no collision with user identifiers. Rust keywords handled.
8. Type table: `TypeRef` normalization helpers live in backend; resolve alias chains,
   `integer`, `float`, `boolean`, `string`, `char`, `bigInteger`, `rational`, `bigRational`,
   `complex`, `bin64`, `bin32`, `bitset`, `array`, `hash`, `set`, `file`, `text`, etc.
   `default_<Struct>` evaluates field initializers in order (each field parameter cell
   passed to `make_struct`).
9. Codegen must be deterministic (no Python set iteration order in output unless sorted).

Backend tests go in `compiler/rs7c/backend/tests/`; use small AST fixtures (you can
instantiate frontend dataclasses directly for tests before the frontend is finished).
Do not edit outside `compiler/rs7c/backend/`.

## CLI (owned by main agent)

`compiler/rs7c/cli.py` + executable script `rs7c` / `rs7c.cmd`; calls frontend
`parse_file(path, ...)` then `backend.generate_rust(program, ...)`, writes `<cache>/<name>.rs`,
invokes `rustc`, runs executable for `run`. `tools/` agent builds corpus runner scripts.
