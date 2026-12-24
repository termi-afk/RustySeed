"""Unit tests for the rustySeed backend (hand-built duck-typed AST fixtures)."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

_THIS = Path(__file__).resolve()
sys.path.insert(0, str(_THIS.parents[3]))

from rs7c.backend import CodegenError, generate_rust


# ---------------------------------------------------------------- fixture nodes
def N(clsname, **kw):
    cls = type(clsname, (), {})
    obj = cls()
    obj.line = kw.pop("line", 0)
    obj.col = kw.pop("col", 0)
    obj.__dict__.update(kw)
    return obj


def T(name):
    return N("TypeRef", kind="named", name=name, raw=name)


def TStruct(raw="struct", fields=None):
    return N("TypeRef", kind="struct", name="", raw=raw, fields=fields or [])


def TArr(elem, raw=None, index=None):
    return N("TypeRef", kind="array", elem=elem, index=index,
             raw=raw or ("array " + elem.raw))


def THash(key, elem):
    return N("TypeRef", kind="hash", key=key, elem=elem,
             raw="hash [%s] %s" % (key.raw, elem.raw))


def TFunc(ret):
    return N("TypeRef", kind="named", name="func", elem=ret, raw="func " + ret.raw)


def P(name, type, mode="in", default=None):
    return N("Param", name=name, mode=mode, type=type, default=default)


def V(name, type, init=None, const=False, is_forward=False):
    return N("VarDecl", name=name, type=type, init=init, const=const,
             is_default=False, is_forward=is_forward)


def TypeDecl(name, type, struct_fields=None, is_new_struct=False, enum_values=None):
    return N("TypeDecl", name=name, type=type, struct_fields=struct_fields,
             is_new_struct=is_new_struct, enum_values=enum_values)


def StructDecl(name, fields):
    t = TStruct(raw="struct", fields=fields)
    return TypeDecl(name, t, struct_fields=fields, is_new_struct=True)


def F(name, is_proc=True, ret_type=None, params=None, body=None, *,
      result_name=None, result_type=None, result_init=None, locals=None,
      forward=False, is_operator=False, operator=None):
    return N("FuncDecl", name=name, is_proc=is_proc, ret_type=ret_type,
             params=params or [], result_name=result_name, result_type=result_type,
             result_init=result_init, locals=locals or [], body=body or [],
             forward=forward, dynamic=False, is_operator=is_operator,
             operator=operator)


def Prog(items):
    return N("Program", source_path="fixture.sd7", items=items,
             includes=[], included_files=[], stdlib_includes=[])


def Lit(value, kind=None):
    if kind is None:
        if value is None:
            kind = "null"
        elif isinstance(value, bool):
            kind = "bool"
        elif isinstance(value, int):
            kind = "int"
        elif isinstance(value, float):
            kind = "float"
        else:
            kind = "string"
    return N("Literal", value=value, kind=kind)


def Name(s):
    return N("Name", name=s)


def Bin(op, left, right):
    return N("Binary", op=op, left=left, right=right)


def Join(*items):
    res = items[0]
    for it in items[1:]:
        res = Bin("<&", res, it)
    return res


def Un(op, expr):
    return N("Unary", op=op, expr=expr)


def Call(name, *args):
    return N("Call", name=name, args=list(args))


def Idx(base, index):
    return N("Index", base=base, index=index)


def Fld(base, name):
    return N("Field", base=base, name=name)


def LitSeries(start, stop):
    return N("RangeExpr", start=start, end=stop)


def SetLit(*elems):
    return N("SetLit", elements=list(elems))


def ArrLit(*elems, start=None):
    return N("ArrayLit", elements=list(elems), start=start)


def ArrGen(start, stop=None, length=None, value=None, mode="range"):
    return N("ArrayGen", start=start, stop=stop, length=length, value=value, mode=mode)


def Ternary(cond, a, b):
    return N("Ternary", cond=cond, then_expr=a, else_expr=b)


def StmtAssign(target, op, value):
    return N("AssignStmt", target=target, op=op, value=value)


def StmtAtAssign(target, index, value):
    return N("AtAssignStmt", target=target, index=index, value=value)


def StmtExpr(expr):
    return N("ExprStmt", expr=expr)


def StmtIf(branches, else_body=None):
    return N("IfStmt", branches=branches, else_body=else_body)


def StmtWhile(cond, body):
    return N("WhileStmt", cond=cond, body=body)


def StmtRepeat(body, cond):
    return N("RepeatStmt", body=body, cond=cond)


def StmtFor(body, *, var=None, key_var=None, container=False, expr=None,
            start=None, end=None, direction=None, step=None, until=None):
    return N("ForStmt", body=body, var=var, key_var=key_var, container=container,
             expr=expr, start=start, end=end, direction=direction, step=step,
             until=until)


def StmtCase(expr, whens, otherwise=None):
    return N("CaseStmt", expr=expr, whens=whens, otherwise=otherwise)


def StmtBlock(body, catches=None, otherwise=None):
    return N("BlockStmt", body=body, catches=catches or [], otherwise=otherwise)


def StmtReturn(value=None):
    return N("ReturnStmt", value=value)


def StmtRaise(exception):
    return N("RaiseStmt", exception=exception)


def StmtAssert(cond):
    return N("AssertStmt", cond=cond)


def StmtNoop():
    return N("NoopStmt")


# ---------------------------------------------------------------- rustc harness
_RUSTC = shutil.which("rustc") or "/usr/local/cargo/bin/rustc"
_HARNESS_DIR = None
_RLIB = None


def _ensure_stub():
    global _HARNESS_DIR, _RLIB
    if _RLIB is not None:
        return _RLIB
    _HARNESS_DIR = tempfile.mkdtemp(prefix="rs7backend-")
    rlib = os.path.join(_HARNESS_DIR, "librs7_runtime.rlib")
    stub_src = str(_THIS.parent / "stub_runtime.rs")
    r = subprocess.run(
        [_RUSTC, "--edition=2021", "--crate-name", "rs7_runtime", "--crate-type", "rlib",
         stub_src, "-o", rlib],
        capture_output=True, text=True,
    )
    if r.returncode != 0:
        raise RuntimeError("failed to build stub runtime:\n" + r.stderr)
    _RLIB = rlib
    return rlib


def compile_run(program, *, source_name="fixture", env=None, strict=True):
    rlib = _ensure_stub()
    d = tempfile.mkdtemp(prefix="rs7gen-", dir=_HARNESS_DIR)
    rs_path = os.path.join(d, source_name + ".rs")
    exe_path = os.path.join(d, source_name + ".exe")
    rust_text = generate_rust(program, source_name=source_name, strict=strict)
    with open(rs_path, "w", encoding="utf-8") as fh:
        fh.write(rust_text)
    r = subprocess.run(
        [_RUSTC, "--edition=2021", rs_path, "--extern",
         "rs7_runtime=" + rlib, "-o", exe_path],
        capture_output=True, text=True,
    )
    if r.returncode != 0:
        raise AssertionError("rustc failed:\n" + r.stderr + "\n--- generated ---\n" + rust_text)
    run_env = os.environ.copy()
    if env:
        run_env.update(env)
    rr = subprocess.run([exe_path], capture_output=True, text=True, timeout=30, env=run_env)
    return rr.returncode, rr.stdout, rr.stderr, rust_text


# ---------------------------------------------------------------- tests
class BackendTests(unittest.TestCase):
    maxDiff = None

    def test_hello_world(self):
        prog = Prog([
            F("main", True, None, [], [
                StmtExpr(Call("writeln", Lit("Hello, world!"))),
            ]),
        ])
        rc, out, err, rust = compile_run(prog)
        self.assertEqual(rc, 0)
        self.assertEqual(out, "Hello, world!\n")
        self.assertIn("fn main()", rust)
        self.assertIn("use rs7_runtime::*;", rust)

    def test_fib_recursive_and_return_form(self):
        fib = F("fib", False, T("integer"),
                [P("n", T("integer"))],
                [StmtIf(
                    [(Bin("<=", Name("n"), Lit(1)), [StmtAssign(Name("f"), ":=", Name("n"))])],
                    [StmtAssign(Name("f"), ":=",
                                 Bin("+", Call("fib", Bin("-", Name("n"), Lit(1))),
                                     Call("fib", Bin("-", Name("n"), Lit(2)))))]
                )],
                result_name="f", result_type=T("integer"), result_init=Lit(0))
        fib2 = F("fib2", False, T("integer"),
                 [P("n", T("integer"))],
                 [StmtReturn(Bin("+", Call("fib2", Bin("-", Name("n"), Lit(1))),
                                Call("fib2", Bin("-", Name("n"), Lit(2)))))],
                 result_name="__result", result_type=T("integer"))
        # fib2 with n <= 1 should return n; use an explicit if
        fib2.body = [StmtIf(
            [(Bin("<=", Name("n"), Lit(1)), [StmtReturn(Name("n"))])],
            [StmtReturn(Bin("+", Call("fib2", Bin("-", Name("n"), Lit(1))),
                             Call("fib2", Bin("-", Name("n"), Lit(2)))))],
        )]
        main = F("main", True, None, [], [
            StmtExpr(Call("writeln", Call("str", Call("fib", Lit(10))))),
            StmtExpr(Call("writeln", Call("str", Call("fib2", Lit(10))))),
        ])
        rc, out, err, _ = compile_run(Prog([fib, fib2, main]))
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "55\n55\n")

    def test_all_loop_forms(self):
        decls = [
            V("sum", T("integer"), Lit(0)),
            V("cnt", T("integer"), Lit(0)),
            V("n", T("integer"), Lit(0)),
            V("chars", T("string"), Lit("")),
            V("s", T("string"), Lit("abc")),
            V("a", TArr(T("integer")), ArrLit(Lit(10), Lit(20), Lit(30))),
        ]
        body = [
            # numeric to
            StmtFor([StmtAssign(Name("sum"), "+:=", Name("i"))],
                    var="i", start=Lit(1), end=Lit(4), direction="to"),
            # numeric downto with step
            StmtFor([StmtAssign(Name("cnt"), "+:=", Lit(1))],
                    var="i", start=Lit(8), end=Lit(2), direction="downto", step=Lit(3)),
            # numeric until
            StmtFor([StmtAssign(Name("sum"), "+:=", Name("i"))],
                    var="i", start=Lit(1), end=Lit(10), direction="to",
                    until=Bin(">", Name("i"), Lit(3))),
            # container values
            StmtFor([StmtAssign(Name("sum"), "+:=", Name("x"))],
                    var="x", container=True, expr=Name("a")),
            # container keys
            StmtFor([StmtAssign(Name("cnt"), "+:=", Name("k"))],
                    key_var="k", container=True, expr=Name("a")),
            # container pairs (value, key)
            StmtFor([StmtAssign(Name("cnt"), "+:=", Bin("+", Name("v"), Name("k")))],
                    var="v", key_var="k", container=True, expr=Name("a")),
            # string container
            StmtFor([StmtAssign(Name("chars"), "&:=", Call("str", Name("ch")))],
                    var="ch", container=True, expr=Name("s")),
            # while
            StmtWhile(Bin("<", Name("n"), Lit(3)), [
                StmtAssign(Name("n"), "+:=", Lit(1)),
            ]),
            StmtAssign(Name("sum"), "+:=", Name("n")),
            # repeat until
            StmtRepeat([StmtAssign(Name("n"), "+:=", Lit(1))],
                       Bin(">=", Name("n"), Lit(5))),
            StmtAssign(Name("sum"), "+:=", Name("n")),
            # noop
            StmtNoop(),
            StmtExpr(Call("writeln", Bin("<&", Bin("<&", Bin("<&",
                      Call("str", Name("sum")), Lit(" ")), Call("str", Name("cnt"))),
                      Bin("<&", Lit(" "), Name("chars"))))),
        ]
        main = F("main", True, None, [], body, locals=decls)
        rc, out, err, _ = compile_run(Prog([main]))
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "84 75 abc\n")

    def test_arrays_slices_and_generators(self):
        decls = [
            V("a", TArr(T("integer")), ArrLit(Lit(3), Lit(1), Lit(2))),
            V("b", TArr(T("integer")), None),
            V("c", TArr(T("integer")), None),
            V("g", TArr(T("integer")), None),
            V("r", TArr(T("integer")), None),
            V("e", TArr(T("integer")), Bin("times", Lit(0), Lit(0))),
        ]
        body = [
            StmtAssign(Idx(Name("a"), Lit(2)), ":=", Lit(9)),
            StmtAssign(Name("a"), "&:=", Lit(7)),
            StmtAssign(Name("b"), ":=", N("Slice", base=Name("a"), kind="..",
                                           start=Lit(2), end=Lit(3))),
            StmtAssign(Name("c"), ":=", N("Slice", base=Name("b"), kind="len",
                                           start=Lit(1), length=Lit(1))),
            StmtAssign(Name("g"), ":=", ArrGen(Lit(5), length=Lit(3), value=Lit(4), mode="len")),
            StmtAssign(Name("r"), ":=", ArrGen(Lit(2), stop=Lit(4), value=Lit(8), mode="range")),
            StmtAtAssign(Name("a"), Lit(1), Lit(5)),
            StmtExpr(Call("writeln", Join(
                Call("str", Call("length", Name("a"))), Lit(" "),
                Call("str", Idx(Name("a"), Lit(1))), Lit(" "),
                Call("str", Idx(Name("a"), Lit(4))), Lit(" "),
                Call("str", Idx(Name("b"), Lit(1))), Lit(" "),
                Call("str", Idx(Name("b"), Lit(2))), Lit(" "),
                Call("str", Idx(Name("c"), Lit(1))), Lit(" "),
                Call("str", Idx(Name("g"), Lit(5))), Lit(" "),
                Call("str", Idx(Name("g"), Lit(7))), Lit(" "),
                Call("str", Idx(Name("r"), Lit(2))), Lit(" "),
                Call("str", Idx(Name("r"), Lit(4))), Lit(" "),
                Call("str", Call("length", Name("r"))), Lit(" "),
                Call("str", Call("length", Name("e"))),
            ))),
        ]
        main = F("main", True, None, [], body, locals=decls)
        rc, out, err, _ = compile_run(Prog([main]))
        self.assertEqual(rc, 0, err)
        # a=[5,9,2,7] len4; b=[9,2]; c=[9]; g start=5 [4,4,4]; r start=2 [8,8,8]; e empty
        self.assertEqual(out, "4 5 7 9 2 9 4 4 8 8 3 0\n")

    def test_structs_defaults_and_fields(self):
        fields = [
            V("x", T("integer"), Lit(1)),
            V("y", T("integer"), Lit(2)),
            V("xs", TArr(T("integer")), Bin("times", Lit(0), Lit(0))),
        ]
        point = StructDecl("Point", fields)
        make_pt = F("makePoint", False, T("Point"),
                    [P("x", T("integer")), P("y", T("integer"))],
                    [StmtAssign(Fld(Name("p"), "x"), ":=", Name("x")),
                     StmtAssign(Fld(Name("p"), "y"), ":=", Name("y"))],
                    result_name="p", result_type=T("Point"),
                    result_init=Fld(Name("Point"), "value"))
        sum_pt = F("sumPoint", False, T("integer"), [P("p", T("Point"))],
                   [StmtReturn(Bin("+", Fld(Name("p"), "x"), Fld(Name("p"), "y")))],
                   result_name="__result", result_type=T("integer"))
        main_locals = [
            V("p", T("Point"), Fld(Name("Point"), "value")),
            V("q", T("Point"), None),
        ]
        main_body = [
            StmtAssign(Fld(Name("p"), "y"), ":=", Lit(20)),
            StmtAssign(Fld(Name("p"), "x"), "+:=", Lit(5)),
            StmtAssign(Fld(Name("p"), "xs"), "&:=", Fld(Name("p"), "x")),
            StmtAssign(Fld(Name("p"), "xs"), "&:=", Fld(Name("p"), "y")),
            StmtAssign(Name("q"), ":=", Call("makePoint", Lit(7), Lit(8))),
            StmtExpr(Call("writeln", Join(
                Call("str", Fld(Name("p"), "x")), Lit(","),
                Call("str", Fld(Name("p"), "y")), Lit(":"),
                Call("str", Call("sumPoint", Name("p"))), Lit(":"),
                Call("str", Call("length", Fld(Name("p"), "xs"))), Lit(":"),
                Call("str", Idx(Fld(Name("p"), "xs"), Lit(2)))))),
            StmtExpr(Call("writeln", Join(
                Call("str", Fld(Name("q"), "x")), Lit(","),
                Call("str", Fld(Name("q"), "y"))))),
        ]
        main = F("main", True, None, [], main_body, locals=main_locals)
        rc, out, err, rust = compile_run(Prog([point, make_pt, sum_pt, main]))
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "6,20:26:2:20\n7,8\n")
        self.assertIn("fn rs7_default_Point", rust)

    def test_hash_literal_default_index_and_iteration(self):
        map_ty = TypeDecl("IntMap", THash(T("string"), T("integer")))
        decls = [
            V("m", T("IntMap"), Fld(Name("IntMap"), "value")),
            V("sum", T("integer"), Lit(0)),
        ]
        body = [
            StmtAtAssign(Name("m"), Lit("a"), Lit(1)),
            StmtAtAssign(Name("m"), Lit("b"), Lit(2)),
            StmtAssign(Idx(Name("m"), Lit("a")), ":=", Lit(3)),
            StmtFor([StmtAssign(Name("sum"), "+:=", Idx(Name("m"), Name("k")))],
                    key_var="k", container=True, expr=Name("m")),
            StmtExpr(Call("writeln", Join(
                Call("str", Idx(Name("m"), Lit("a"))), Lit(" "),
                Call("str", Idx(Name("m"), Lit("b"))), Lit(" "),
                Call("str", Idx(Name("m"), Bin("default", Lit("z"), Lit(0)))), Lit(" "),
                Call("str", Call("length", Name("m"))), Lit(" "),
                Call("str", Name("sum")), Lit(" "),
                Call("str", Bin("in", Lit("b"), Name("m")))))),
        ]
        main = F("main", True, None, [], body, locals=decls)
        rc, out, err, _ = compile_run(Prog([map_ty, main]))
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "3 2 0 2 5 TRUE\n")

    def test_exceptions_blocks_and_return(self):
        def boom():
            return F("boom", True, None, [P("x", T("integer"))], [
                StmtIf([(Bin("<", Name("x"), Lit(0)), [StmtRaise(Name("RANGE_ERROR"))])]),
            ])
        escape = F("escape", False, T("integer"), [P("flag", T("boolean"))], [
            StmtBlock([
                StmtIf([(Name("flag"), [StmtReturn(Lit(42))])]),
                StmtAssign(Name("r"), ":=", Lit(1)),
            ]),
        ], result_name="r", result_type=T("integer"), result_init=Lit(0))
        decls = [V("caught", T("boolean"), Lit(False)), V("v", T("integer"), Lit(0))]
        body = [
            StmtBlock([StmtExpr(Call("boom", Un("-", Lit(1))))],
                      catches=[("RANGE_ERROR", [StmtAssign(Name("caught"), ":=", Lit(True))])]),
            StmtBlock([StmtRaise(Name("CUSTOM_ERROR"))],
                      catches=[("RANGE_ERROR", [StmtExpr(Call("writeln", Lit("wrong")))])],
                      otherwise=[StmtAssign(Name("v"), ":=", Lit(7))]),
            StmtExpr(Call("writeln", Bin("<&", Bin("<&", Bin("<&", Bin("<&",
                Call("str", Name("caught")), Lit(" ")),
                Call("str", Name("v"))), Lit(" ")),
                Call("str", Call("escape", Lit(True)))))),
            StmtExpr(Call("writeln", Call("str", Call("escape", Lit(False))))),
        ]
        main = F("main", True, None, [], body, locals=decls)
        rc, out, err, _ = compile_run(Prog([boom(), escape, main]))
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "TRUE 7 42\n1\n")

    def test_exit_not_caught_and_uncaught_exception(self):
        def main_exit():
            return F("main", True, None, [], [
                StmtBlock([StmtExpr(Call("exit", Lit(7)))],
                          catches=[("RANGE_ERROR", [StmtExpr(Call("writeln", Lit("caught")))])],
                          otherwise=[StmtExpr(Call("writeln", Lit("otherwise")))]),
            ])
        rc, out, err, _ = compile_run(Prog([main_exit()]))
        self.assertEqual((rc, out), (7, ""))

        main_raise = F("main", True, None, [], [StmtRaise(Name("BOOM_ERROR"))])
        rc, out, err, _ = compile_run(Prog([main_raise]))
        self.assertEqual(rc, 1)
        self.assertIn("BOOM_ERROR", err)

    def test_overloads_shadowing_and_runtime_dispatch(self):
        field_size = V("size", T("integer"), Lit(0))
        field_heap = V("heap", TArr(T("integer")), Bin("times", Lit(0), Lit(0)))
        heap_ty = StructDecl("BinaryHeap", [field_size, field_heap])
        user_len = F("length", False, T("integer"), [P("h", T("BinaryHeap"))],
                     [StmtReturn(Fld(Name("h"), "size"))],
                     result_name="__result", result_type=T("integer"))
        user_len_int = F("length", False, T("integer"), [P("n", T("integer"))],
                         [StmtReturn(Bin("+", Name("n"), Lit(100)))],
                         result_name="__result", result_type=T("integer"))
        fmt_int = F("fmt", False, T("string"), [P("x", T("integer"))],
                    [StmtReturn(Lit("int"))], result_name="__result", result_type=T("string"))
        fmt_str = F("fmt", False, T("string"), [P("s", T("string"))],
                    [StmtReturn(Lit("str"))], result_name="__result", result_type=T("string"))
        fmt_two = F("fmt", False, T("string"), [P("x", T("integer")), P("y", T("integer"))],
                    [StmtReturn(Lit("two"))], result_name="__result", result_type=T("string"))
        decls = [
            V("h", T("BinaryHeap"), Fld(Name("BinaryHeap"), "value")),
        ]
        body = [
            StmtAssign(Fld(Name("h"), "size"), ":=", Lit(5)),
            StmtExpr(Call("writeln", Join(
                Call("fmt", Lit(1)), Lit(" "),
                Call("fmt", Lit("a")), Lit(" "),
                Call("fmt", Call("rand", Lit(1), Lit(3))), Lit(" "),
                Call("fmt", Lit(1), Lit(2)), Lit(" "),
                Call("str", Call("length", Name("h"))), Lit(" "),
                Call("str", Call("length", Call("rand", Lit(1), Lit(3)))), Lit(" "),
                Call("str", Call("length", Call("getenv", Lit("RS7_BACKEND_NONEXISTENT_VAR"))))))),
            StmtExpr(Call("writeln", Call("str", Call("length", ArrLit(Lit(1), Lit(2), Lit(3)))))),
        ]
        main = F("main", True, None, [], body, locals=decls)
        rc, out, err, rust = compile_run(Prog([heap_ty, user_len, user_len_int, fmt_int, fmt_str, fmt_two, main]))
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "int str int two 5 101 0\n3\n")
        self.assertIn("rs7_matches", rust)

    def test_aliases_and_default_constructors(self):
        types = [
            TypeDecl("IntAlias", T("integer")),
            TypeDecl("IntAlias2", T("IntAlias")),
            TypeDecl("IntList", TArr(T("integer"))),
            TypeDecl("IntMap", THash(T("string"), T("integer"))),
            TypeDecl("StrAlias", T("string")),
        ]
        add_one = F("addOne", False, T("IntAlias"), [P("x", T("IntAlias"))],
                    [StmtReturn(Bin("+", Name("x"), Lit(1)))],
                    result_name="__result", result_type=T("IntAlias"))
        decls = [
            V("n", T("IntAlias2"), Fld(Name("IntAlias2"), "value")),
            V("xs", T("IntList"), Fld(Name("IntList"), "value")),
            V("m", T("IntMap"), Fld(Name("IntMap"), "value")),
            V("s", T("StrAlias"), Bin("&", Fld(Name("StrAlias"), "value"), Lit("hi"))),
        ]
        body = [
            StmtAssign(Name("n"), ":=", Lit(4)),
            StmtAssign(Name("n"), "+:=", Lit(3)),
            StmtAssign(Name("xs"), ":=", ArrLit(Lit(1), Lit(2), Lit(3))),
            StmtAtAssign(Name("m"), Lit("k"), Lit(9)),
            StmtExpr(Call("writeln", Join(
                Call("str", Name("n")), Lit(" "),
                Call("str", Call("length", Name("xs"))), Lit(" "),
                Call("str", Idx(Name("xs"), Lit(2))), Lit(" "),
                Call("str", Idx(Name("m"), Lit("k"))), Lit(" "),
                Name("s"), Lit(" "),
                Call("str", Call("addOne", Name("n")))))),
        ]
        main = F("main", True, None, [], body, locals=decls)
        rc, out, err, _ = compile_run(Prog(types + [add_one, main]))
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "7 3 2 9 hi 8\n")

    def test_lazy_logical_ternary_case_assert_operator_bare_proc(self):
        noop_proc = F("noopProc", True, None, [], [
            StmtExpr(Call("writeln", Lit("bare"))),
        ])
        # user operator + for integer returns a - b (body uses builtin -)
        op_plus = F("operator:+", False, T("integer"),
                    [P("a", T("integer")), P("b", T("integer"))],
                    [StmtReturn(Bin("-", Name("a"), Name("b")))],
                    result_name="__result", result_type=T("integer"),
                    is_operator=True, operator="+")
        decls = [V("res", T("integer"), Lit(0))]
        body = [
            StmtExpr(Call("writeln", Call("str",
                Bin("and", Lit(False), Bin("=", Bin("div", Lit(1), Lit(0)), Lit(0)))))),
            StmtExpr(Call("writeln", Call("str",
                Bin("or", Lit(True), Bin("=", Bin("div", Lit(1), Lit(0)), Lit(0)))))),
            StmtExpr(Call("writeln", Call("str",
                Ternary(Lit(True), Lit(5), Bin("div", Lit(1), Lit(0)))))),
            StmtExpr(Call("writeln", Call("str",
                Ternary(Lit(False), Bin("div", Lit(1), Lit(0)), Lit(6))))),
            StmtCase(Name("res"), [
                (SetLit(LitSeries(Lit(1), Lit(2))), [StmtExpr(Call("writeln", Lit("in"))) ]),
                (SetLit(Lit(5)), [StmtExpr(Call("writeln", Lit("five")))]),
            ], otherwise=[StmtExpr(Call("writeln", Lit("other")))]),
            StmtAssign(Name("res"), ":=", Lit(5)),
            StmtCase(Name("res"), [
                (SetLit(LitSeries(Lit(1), Lit(2))), [StmtExpr(Call("writeln", Lit("in")))]),
                (SetLit(Lit(5)), [StmtExpr(Call("writeln", Lit("five")))]),
            ], otherwise=[StmtExpr(Call("writeln", Lit("other")))]),
            StmtAssign(Name("res"), ":=", Lit(9)),
            StmtCase(Name("res"), [
                (SetLit(LitSeries(Lit(1), Lit(2))), [StmtExpr(Call("writeln", Lit("in")))]),
                (SetLit(Lit(5)), [StmtExpr(Call("writeln", Lit("five")))]),
            ], otherwise=[StmtExpr(Call("writeln", Lit("other")))]),
            StmtAssert(Lit(True)),
            StmtExpr(Name("noopProc")),
            StmtExpr(Call("writeln", Call("str", Bin("+", Lit(1), Lit(3))))),
        ]
        main = F("main", True, None, [], body, locals=decls)
        rc, out, err, _ = compile_run(Prog([noop_proc, op_plus, main]))
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "FALSE\nTRUE\n5\n6\nother\nfive\nother\nbare\n-2\n")

    def test_param_modes_inout_out_invar(self):
        bump = F("bump", True, None,
                 [P("x", T("integer"), mode="inout"), P("by", T("integer"))],
                 [StmtAssign(Name("x"), "+:=", Name("by"))])
        set_val = F("setVal", True, None,
                    [P("x", T("integer"), mode="out")],
                    [StmtAssign(Name("x"), ":=", Lit(42))])
        copy_var = F("copyVar", False, T("integer"),
                     [P("x", T("integer"), mode="in var")],
                     [StmtAssign(Name("x"), "+:=", Lit(1)), StmtReturn(Name("x"))],
                     result_name="__result", result_type=T("integer"))
        decls = [V("a", T("integer"), Lit(5)), V("b", T("integer"), Lit(0)), V("c", T("integer"), Lit(3))]
        body = [
            StmtExpr(Call("bump", Name("a"), Lit(2))),
            StmtExpr(Call("setVal", Name("b"))),
            StmtExpr(Call("writeln", Join(
                Call("str", Name("a")), Lit(" "),
                Call("str", Name("b")), Lit(" "),
                Call("str", Call("copyVar", Name("c"))), Lit(" "),
                Call("str", Name("c"))))),
        ]
        main = F("main", True, None, [], body, locals=decls)
        rc, out, err, _ = compile_run(Prog([bump, set_val, copy_var, main]))
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "7 42 4 3\n")

    def test_call_by_name_func_parameter(self):
        twice = F("sumTwice", False, T("integer"), [P("f", TFunc(T("integer")))], [
            StmtAssign(Name("r"), ":=", Name("f")),
            StmtAssign(Name("x"), ":=", Lit(5)),
            StmtAssign(Name("r"), "+:=", Name("f")),
        ], result_name="r", result_type=T("integer"), result_init=Lit(0))
        main = F("main", True, None, [], [
            StmtExpr(Call("writeln", Join(Call("str", Call("sumTwice", Bin("+", Bin("*", Name("x"), Lit(2)), Name("c")))),
                                          Lit(" "), Call("str", Name("x"))))),
        ], locals=[V("c", T("integer"), Lit(1))])
        prog = Prog([V("x", T("integer"), Lit(2)), twice, main])
        rc, out, err, _ = compile_run(prog)
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "16 5\n")

    def test_fixed_size_array_defaults(self):
        rc4_ty = TypeDecl("Rc4Box", TArr(T("integer"), raw="array [0 .. 255] integer",
                                         index=N("TypeRef", kind="subrange", low=Lit(0), high=Lit(255), raw="0..255")))
        pair_ty = TypeDecl("Pair", TArr(T("string"), raw="array [2] string",
                                        index=N("TypeRef", kind="unknown", raw="2")))
        decls = [V("s", T("Rc4Box"), Fld(Name("Rc4Box"), "value")),
                 V("p", T("Pair"), Fld(Name("Pair"), "value"))]
        body = [
            StmtAssign(Idx(Name("s"), Lit(0)), ":=", Lit(5)),
            StmtAssign(Idx(Name("s"), Lit(255)), ":=", Lit(9)),
            StmtAssign(Idx(Name("p"), Lit(1)), ":=", Lit("a")),
            StmtAssign(Idx(Name("p"), Lit(2)), ":=", Lit("b")),
            StmtExpr(Call("writeln", Join(
                Call("str", Call("length", Name("s"))), Lit(" "),
                Call("str", Idx(Name("s"), Lit(0))), Lit(" "),
                Call("str", Idx(Name("s"), Lit(255))), Lit(" "),
                Call("str", Call("length", Name("p"))), Lit(" "),
                Idx(Name("p"), Lit(1)), Lit(" "),
                Idx(Name("p"), Lit(2))))),
        ]
        main = F("main", True, None, [], body, locals=decls)
        rc, out, err, _ = compile_run(Prog([rc4_ty, pair_ty, main]))
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "256 5 9 2 a b\n")

    def test_globals_init_order_and_no_main(self):
        main = F("main", True, None, [], [
            StmtExpr(Call("writeln", Call("str", Name("b")))),
        ])
        prog = Prog([
            V("a", T("integer"), Lit(2)),
            V("b", T("integer"), Bin("*", Name("a"), Lit(3))),
            main,
        ])
        rc, out, err, rust = compile_run(prog)
        self.assertEqual(rc, 0, err)
        self.assertEqual(out, "6\n")
        self.assertIn("struct Globals", rust)
        self.assertIn("fn init_globals", rust)
        prog2 = Prog([V("x", T("integer"), Lit(0))])
        rc, out, err, _ = compile_run(prog2)
        self.assertEqual((rc, out), (0, ""))

    def test_codegen_error_and_lenient_mode(self):
        bad = Prog([F("main", True, None, [], [
            N("AssignStmt", target=Lit(1), op=":=", value=Lit(2), line=17, col=3),
        ])])
        with self.assertRaises(CodegenError) as cm:
            generate_rust(bad, source_name="bad.sd7")
        e = cm.exception
        self.assertEqual(e.line, 17)
        self.assertEqual(e.column, 3)
        self.assertIn("lvalue", e.message)
        self.assertIn("fixture.sd7", str(e))
        text = generate_rust(bad, source_name="bad.sd7", strict=False)
        self.assertIn("UNSUPPORTED_LVALUE", text)

        weird = Prog([F("main", True, None, [], [
            StmtExpr(Call("writeln", N("MysteryExpr", line=5))),
        ])])
        with self.assertRaises(CodegenError) as cm2:
            generate_rust(weird)
        self.assertEqual(cm2.exception.line, 5)
        text2 = generate_rust(weird, strict=False)
        self.assertIn("UNSUPPORTED:MysteryExpr", text2)
        # lenient generated code must compile as well (runtime returns UNKNOWN_BUILTIN)
        rc, out, err, _ = compile_run(weird, strict=False)
        self.assertEqual(rc, 1)
        self.assertIn("UNSUPPORTED:MysteryExpr", err)


if __name__ == "__main__":
    unittest.main()
