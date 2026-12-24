"""Unit tests for the rustySeed Seed7 frontend."""
import os
import sys
import tempfile
import unittest

RS7C = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
if RS7C not in sys.path:
    sys.path.insert(0, RS7C)

import frontend
from frontend import (
    ArrayGen, ArrayLit, AssertStmt, AssignStmt, AtAssignStmt, Binary, BlockStmt,
    Call, CaseStmt, ExprStmt, Field, ForStmt, FuncDecl, IfStmt, Index, Literal,
    Name, NoopStmt, Param, ParseError, Program, RaiseStmt, RangeExpr, RepeatStmt,
    ReturnStmt, SetLit, Slice, Ternary, TypeDecl, TypeRef, Unary, VarDecl,
    WhileStmt, parse_file, parse_source,
)
from frontend.lexer import tokenize


def items_of(src):
    return parse_source(src).items


def expr_of(src):
    """Parse an expression as a return body and return its expression."""
    prog = parse_source("const func integer: f is return " + src + ";")
    stmt = prog.items[0].body[0]
    assert isinstance(stmt, ReturnStmt)
    return stmt.value


class TestAST(unittest.TestCase):
    def test_dataclasses_constructible_by_keyword(self):
        tr = TypeRef(kind="named", name="integer", raw="integer", line=1, col=2)
        p = Param(name="x", mode="in", type=tr)
        v = VarDecl(name="v", type=tr, init=Literal(value=1, kind="int"))
        td = TypeDecl(name="T", type=tr)
        fd = FuncDecl(name="f", is_proc=False, ret_type=tr, params=[p])
        pr = Program(source_path="<x>", items=[v, td, fd])
        self.assertEqual(pr.items[0].name, "v")
        self.assertEqual(fd.params[0].mode, "in")
        self.assertEqual(Literal(value=1, kind="int", line=3, col=4).line, 3)

        nodes = [
            AssignStmt(target=Name(name="x"), op=":=", value=Literal(value=1, kind="int")),
            AtAssignStmt(target=Name(name="x"), index=Literal(value=1, kind="int"),
                         value=Literal(value=2, kind="int")),
            IfStmt(branches=[(Literal(value=True, kind="bool"), [])]),
            WhileStmt(cond=Literal(value=True, kind="bool"), body=[]),
            RepeatStmt(body=[], cond=Literal(value=True, kind="bool")),
            ForStmt(body=[]), CaseStmt(expr=Name(name="x"), whens=[]),
            BlockStmt(body=[]), ReturnStmt(value=None), RaiseStmt(exception=Name(name="E")),
            AssertStmt(cond=Literal(value=True, kind="bool")),
            ExprStmt(expr=Name(name="f")), NoopStmt(), Unary(op="not", expr=Name(name="a")),
            Binary(op="+", left=Name(name="a"), right=Name(name="b")),
            Ternary(cond=Name(name="a"), then_expr=Name(name="b"), else_expr=Name(name="c")),
            Call(name="f", args=[]), Index(base=Name(name="a"), index=Literal(value=1, kind="int")),
            Slice(base=Name(name="a"), kind="..", start=None, end=None),
            Field(base=Name(name="T"), name="value"),
            ArrayLit(elements=[]), ArrayGen(start=Literal(value=1, kind="int")),
            SetLit(elements=[]), RangeExpr(start=Literal(value=1, kind="int"),
                                           end=Literal(value=2, kind="int")),
        ]
        for n in nodes:
            self.assertIsNotNone(n)

    def test_public_api_exports(self):
        for name in ["parse_source", "parse_file", "ParseError", "Program", "Literal",
                     "TypeRef", "FuncDecl", "ForStmt", "ArrayGen", "RangeExpr"]:
            self.assertTrue(hasattr(frontend, name), name)


class TestLexer(unittest.TestCase):
    def test_comments_nested_and_hash_vs_based(self):
        src = "1 # comment (* not nested\n(* outer (* inner *) still outer *) 16#FF 2#1010 8#17 # tail\n2"
        toks = [t for t in tokenize(src) if t.kind != "eof"]
        self.assertEqual([(t.kind, t.value) for t in toks],
                         [("int", 1), ("int", 0xFF), ("int", 0b1010), ("int", 0o17), ("int", 2)])

    def test_integer_literals_bigint(self):
        toks = [t for t in tokenize("123 1_000 123_ 16#FF_ 9223372036854775808") if t.kind != "eof"]
        self.assertEqual(toks[0].kind, "int")
        self.assertEqual(toks[0].value, 123)
        self.assertEqual(toks[1].value, 1000)
        self.assertEqual((toks[2].kind, toks[2].value), ("bigint", 123))
        self.assertEqual((toks[3].kind, toks[3].value), ("bigint", 255))
        self.assertEqual(toks[4].kind, "bigint")
        self.assertEqual(toks[4].value, 1 << 63)

    def test_float_literals(self):
        toks = [t for t in tokenize("1.0 1e6 1E+6 2.5e-3 1_000.5_0 1e1_0") if t.kind != "eof"]
        self.assertTrue(all(t.kind == "float" for t in toks))
        self.assertAlmostEqual(toks[0].value, 1.0)
        self.assertAlmostEqual(toks[1].value, 1e6)
        self.assertAlmostEqual(toks[2].value, 1e6)
        self.assertAlmostEqual(toks[3].value, 2.5e-3)
        self.assertAlmostEqual(toks[4].value, 1000.5)
        self.assertAlmostEqual(toks[5].value, 1e10)

    def test_char_and_string_escapes(self):
        chars = "'a' '\\n' '\\e' '\\65;' '\\16#41;' '\\A' '\\'' '\\\\' ''' '\\255;'"
        toks = [t for t in tokenize(chars) if t.kind != "eof"]
        vals = [t.value for t in toks]
        self.assertEqual(vals, ["a", "\n", "\x1b", "A", "A", "\x01", "'", "\\", "'", "\xff"])

        src = ('"a\\tb\\65;\\16#42;\\n"\n'
               '"x\\\n  \\y"\n'
               '"p\\\n(* c *)\n  \\q"')
        toks = [t for t in tokenize(src) if t.kind == "str"]
        self.assertEqual([t.value for t in toks], ["a\tbAB\n", "xy", "pq"])

    def test_numeric_escape_based(self):
        toks = [t for t in tokenize("'\\8#101;' '\\16#20;'") if t.kind != "eof"]
        self.assertEqual([t.value for t in toks], ["A", " "])

    def test_invalid_lexemes_raise_parse_error(self):
        for bad in ["'ab'", "''", "'\\q'", '"unterminated', "(* unterminated", "16#GG"]:
            with self.assertRaises(ParseError):
                tokenize(bad, "bad.sd7")


class TestPrecedence(unittest.TestCase):
    def test_arithmetic_and_concat(self):
        e = expr_of('"x" <& a + b')
        self.assertIsInstance(e, Binary)
        self.assertEqual(e.op, "<&")
        self.assertIsInstance(e.right, Binary)
        self.assertEqual(e.right.op, "+")

        e = expr_of("a + b <& c = d")
        self.assertEqual(e.op, "<&")
        self.assertEqual(e.left.op, "+")
        self.assertEqual(e.right.op, "=")

    def test_not_comparison_and_boolean(self):
        e = expr_of("not a = b")
        self.assertIsInstance(e, Unary)
        self.assertEqual(e.op, "not")
        self.assertIsInstance(e.expr, Binary)
        self.assertEqual(e.expr.op, "=")

        e = expr_of("a and b or c")
        self.assertEqual(e.op, "or")
        self.assertEqual(e.left.op, "and")

        e = expr_of("a in b and not c not in d")
        self.assertEqual(e.op, "and")
        self.assertEqual(e.left.op, "in")
        self.assertEqual(e.right.op, "not")
        self.assertEqual(e.right.expr.op, "not in")

    def test_power_right_assoc_and_unary(self):
        e = expr_of("2 ** 3 ** 2")
        self.assertEqual(e.op, "**")
        self.assertEqual(e.left.value, 2)
        self.assertEqual(e.right.op, "**")
        e = expr_of("-a ** 2")
        self.assertIsInstance(e, Unary)
        self.assertEqual(e.op, "-")
        self.assertEqual(e.expr.op, "**")

    def test_ternary_and_format_ops(self):
        e = expr_of("a ? b + 1 : c ? d : e")
        self.assertIsInstance(e, Ternary)
        self.assertEqual(e.then_expr.op, "+")
        self.assertIsInstance(e.else_expr, Ternary)
        e = expr_of("a lpad b")
        self.assertEqual(e.op, "lpad")
        e = expr_of("a exp b")
        self.assertEqual(e.op, "exp")
        e = expr_of("a & b >< c | d")
        self.assertEqual(e.op, "|")
        self.assertEqual(e.left.op, "><")
        self.assertEqual(e.left.left.op, "&")

    def test_division_words_and_shifts(self):
        for op in ["div", "rem", "mdiv", "ceilDiv", "mod", "<<", ">>"]:
            e = expr_of("a " + op + " b")
            self.assertIsInstance(e, Binary)
            self.assertEqual(e.op, op)

    def test_postfix_fields_calls_index_slices(self):
        e = expr_of("f(x).field[1][2..3][..4][5..][6 len 7][8 fixLen 9]")
        self.assertIsInstance(e, Slice)
        self.assertEqual(e.kind, "fixLen")
        self.assertEqual(e.start.value, 8)
        self.assertEqual(e.length.value, 9)
        base = e.base
        self.assertIsInstance(base, Slice)
        self.assertEqual(base.kind, "len")
        self.assertIsInstance(base.base, Slice)
        self.assertEqual(base.base.kind, "..")
        self.assertEqual(base.base.start.value, 5)
        self.assertIsNone(base.base.end)
        self.assertIsInstance(base.base.base, Slice)
        self.assertIsNone(base.base.base.start)
        self.assertEqual(base.base.base.end.value, 4)
        self.assertIsInstance(base.base.base.base, Slice)
        self.assertEqual(base.base.base.base.start.value, 2)
        self.assertEqual(base.base.base.base.end.value, 3)
        self.assertIsInstance(base.base.base.base.base, Index)
        self.assertIsInstance(base.base.base.base.base.base, Field)
        self.assertEqual(base.base.base.base.base.base.name, "field")
        self.assertIsInstance(base.base.base.base.base.base.base, Call)

    def test_type_value_and_parenthesized_hash(self):
        e = expr_of("integer.value")
        self.assertIsInstance(e, Field)
        self.assertEqual(e.base.name, "integer")
        self.assertEqual(e.name, "value")
        e = expr_of("(hash [char] integer).value")
        self.assertIsInstance(e, Field)
        self.assertEqual(e.base.name, "hash [char] integer")
        self.assertEqual(e.name, "value")
        e = expr_of("hashset(string).value")
        self.assertIsInstance(e, Field)
        self.assertEqual(e.base.name, "hashset(string)")

    def test_boolean_null_literals_and_bigint_neg(self):
        self.assertEqual(expr_of("TRUE").kind, "bool")
        self.assertEqual(expr_of("FALSE").value, False)
        self.assertEqual(expr_of("NULL").kind, "null")
        e = expr_of("-9223372036854775808")
        self.assertEqual(e.kind, "int")
        self.assertEqual(e.value, -(1 << 63))
        e = expr_of("123_")
        self.assertEqual(e.kind, "bigint")
        self.assertEqual(e.value, 123)

    def test_postfix_factorial(self):
        e = expr_of("5!")
        self.assertIsInstance(e, Unary)
        self.assertEqual(e.op, "!")


class TestExpressions(unittest.TestCase):
    def test_array_literals_and_generators(self):
        e = expr_of("[] (1, 2, 3)")
        self.assertIsInstance(e, ArrayLit)
        self.assertIsNone(e.start)
        self.assertEqual([x.value for x in e.elements], [1, 2, 3])
        e = expr_of("[0] (1, 2)")
        self.assertIsInstance(e, ArrayLit)
        self.assertEqual(e.start.value, 0)
        e = expr_of("[1 .. 3] times 0")
        self.assertIsInstance(e, ArrayGen)
        self.assertEqual(e.mode, "range")
        self.assertEqual(e.start.value, 1)
        self.assertEqual(e.stop.value, 3)
        self.assertEqual(e.value.value, 0)
        e = expr_of("[0 len 4] times 9")
        self.assertIsInstance(e, ArrayGen)
        self.assertEqual(e.mode, "len")
        self.assertEqual(e.start.value, 0)
        self.assertEqual(e.length.value, 4)
        self.assertEqual(e.value.value, 9)

    def test_set_literals_and_ranges(self):
        e = expr_of("{1, 2 .. 4, 9}")
        self.assertIsInstance(e, SetLit)
        self.assertEqual(len(e.elements), 3)
        self.assertIsInstance(e.elements[1], RangeExpr)
        self.assertEqual(e.elements[1].start.value, 2)
        self.assertEqual(e.elements[1].end.value, 4)
        e = expr_of("{}")
        self.assertEqual(e.elements, [])

    def test_hash_default_index(self):
        e = expr_of('book["title" default ""]')
        self.assertIsInstance(e, Index)
        self.assertIsInstance(e.index, Binary)
        self.assertEqual(e.index.op, "default")
        self.assertEqual(e.index.left.value, "title")
        self.assertEqual(e.index.right.value, "")

    def test_call_zero_and_bare_names(self):
        f = items_of("const proc: p is func begin flush; noop; end func;")[0]
        self.assertIsInstance(f.body[0], ExprStmt)
        self.assertEqual(f.body[0].expr.name, "flush")
        self.assertIsInstance(f.body[1], NoopStmt)


class TestStatements(unittest.TestCase):
    def body_of(self, stmts):
        src = "const proc: p is func begin " + stmts + " end func;"
        return parse_source(src).items[0].body

    def test_assignment_forms(self):
        b = self.body_of("a := 1; a +:= 2; a[1] := 3; a[i] @:= [k] 4; h ><:= x;")
        self.assertEqual(b[0].op, ":=")
        self.assertEqual(b[1].op, "+:=")
        self.assertIsInstance(b[2].target, Index)
        self.assertIsInstance(b[3], AtAssignStmt)
        self.assertIsInstance(b[3].target, Index)
        self.assertEqual(b[3].target.base.name, "a")
        self.assertEqual(b[3].target.index.name, "i")
        self.assertEqual(b[3].index.name, "k")
        self.assertEqual(b[3].value.value, 4)
        self.assertEqual(b[4].target.name, "h")
        self.assertEqual(b[4].op, "><:=")

    def test_if_while_repeat(self):
        b = self.body_of(
            "if a then x := 1; elsif b then x := 2; else x := 3; end if;"
            "while a do x +:= 1; end while;"
            "repeat x -:= 1; until x <= 0;")
        self.assertIsInstance(b[0], IfStmt)
        self.assertEqual(len(b[0].branches), 2)
        self.assertEqual(len(b[0].branches[0][1]), 1)
        self.assertEqual(len(b[0].else_body), 1)
        self.assertIsInstance(b[1], WhileStmt)
        self.assertIsInstance(b[2], RepeatStmt)
        self.assertEqual(b[2].cond.op, "<=")

    def test_for_forms(self):
        b = self.body_of(
            "for i range 1 to 10 do end for;"
            "for i range 10 downto 1 step 2 until i < 3 do end for;"
            "for x range a do end for;"
            "for x key k range a until k > 2 do end for;"
            "for key k range a do end for;")
        f = b[0]
        self.assertFalse(f.container)
        self.assertEqual((f.var, f.direction), ("i", "to"))
        self.assertEqual((f.start.value, f.end.value), (1, 10))
        f = b[1]
        self.assertEqual((f.direction, f.step.value), ("downto", 2))
        self.assertEqual(f.until.op, "<")
        f = b[2]
        self.assertTrue(f.container)
        self.assertEqual((f.var, f.key_var, f.expr.name), ("x", None, "a"))
        f = b[3]
        self.assertTrue(f.container)
        self.assertEqual((f.var, f.key_var, f.expr.name), ("x", "k", "a"))
        self.assertEqual(f.until.op, ">")
        f = b[4]
        self.assertTrue(f.container)
        self.assertEqual((f.var, f.key_var, f.expr.name), (None, "k", "a"))

    def test_case_and_block(self):
        b = self.body_of(
            "case x of when {1}: y := 1; when {2, 3}: y := 2; otherwise: y := 3; end case;"
            "block y := 1; exception catch RANGE_ERROR, NUMERIC_ERROR: y := 0; otherwise: y := 2; end block;")
        self.assertIsInstance(b[0], CaseStmt)
        self.assertEqual(len(b[0].whens), 2)
        self.assertIsInstance(b[0].whens[0][0], SetLit)
        self.assertIsInstance(b[0].whens[1][0], SetLit)
        self.assertEqual(len(b[0].otherwise), 1)
        blk = b[1]
        self.assertIsInstance(blk, BlockStmt)
        self.assertEqual([c[0] for c in blk.catches], ["RANGE_ERROR", "NUMERIC_ERROR"])
        self.assertEqual(len(blk.otherwise), 1)

    def test_return_raise_assert_optional_semicolons(self):
        src = (
            "const proc: p is func\n"
            "  local\n"
            "    var integer: x is 1\n"
            "  begin\n"
            "    assert x = 1;\n"
            "    if x > 0 then return else raise RANGE_ERROR end if\n"
            "  end func\n")
        p = parse_source(src).items[0]
        self.assertIsInstance(p.body[0], AssertStmt)
        self.assertIsInstance(p.body[1], IfStmt)
        self.assertIsInstance(p.body[1].branches[0][1][0], ReturnStmt)
        self.assertIsInstance(p.body[1].else_body[0], RaiseStmt)


class TestDeclarations(unittest.TestCase):
    def test_types_and_struct(self):
        src = """
        const type: Point is new struct
          var integer: x is default;
          var integer: y is 0;
        end struct;
        const type: Grid is array [0 .. 9] array integer;
        const type: Map is hash [string] Point;
        const type: Chars is set of char;
        const type: Small is subrange 1 .. 5;
        const type: Alias is Point;
        const type: Color is new enum RED, GREEN, BLUE end enum;
        """
        items = items_of(src)
        self.assertTrue(all(isinstance(i, TypeDecl) for i in items))
        pt = items[0]
        self.assertTrue(pt.is_new_struct)
        self.assertEqual([f.name for f in pt.struct_fields], ["x", "y"])
        self.assertTrue(pt.struct_fields[0].is_default)
        self.assertEqual(pt.struct_fields[1].init.value, 0)
        self.assertEqual(pt.type.kind, "struct")
        self.assertEqual(items[1].type.kind, "array")
        self.assertEqual(items[1].type.index.kind, "subrange")
        self.assertEqual(items[1].type.elem.kind, "array")
        self.assertEqual(items[2].type.kind, "hash")
        self.assertEqual(items[2].type.key.name, "string")
        self.assertEqual(items[2].type.elem.name, "Point")
        self.assertEqual(items[3].type.kind, "set")
        self.assertEqual(items[4].type.kind, "subrange")
        self.assertEqual(items[5].type.kind, "named")
        self.assertEqual(items[6].enum_values, ["RED", "GREEN", "BLUE"])

    def test_functions_normalization(self):
        src = """
        const func integer: a (in integer: x, inout string: y, out boolean: z, ref integer: r, val char: c, in var integer: v) is func
          result var integer: res is 1;
          local var integer: i is 2;
          begin
            res := x;
          end func;
        const func integer: b (in integer: x) is return x + 1;
        const func integer: c is 42;
        const func boolean: d is func begin end func;
        const proc: e is func begin end func;
        const proc: f (in integer: x) is forward;
        const func color: (in color: col) * (in float: num) is func
          result var color: r is col;
          begin end func;
        const func integer: dyn (in integer: x) is DYNAMIC;
        """
        items = items_of(src)
        a = items[0]
        self.assertFalse(a.is_proc)
        self.assertEqual(a.ret_type.name, "integer")
        self.assertEqual([(p.name, p.mode) for p in a.params],
                         [("x", "in"), ("y", "inout"), ("z", "out"), ("r", "ref"),
                          ("c", "val"), ("v", "in var")])
        self.assertEqual((a.result_name, a.result_type.name, a.result_init.value), ("res", "integer", 1))
        self.assertEqual([v.name for v in a.locals], ["i"])
        self.assertEqual(len(a.body), 1)
        b = items[1]
        self.assertEqual(b.result_name, "__result")
        self.assertEqual(b.result_type.name, "integer")
        self.assertIsNone(b.result_init)
        self.assertIsInstance(b.body[0], ReturnStmt)
        self.assertEqual(b.body[0].value.op, "+")
        c = items[2]
        self.assertEqual(c.result_name, "__result")
        self.assertIsInstance(c.body[0], ReturnStmt)
        self.assertEqual(c.body[0].value.value, 42)
        d = items[3]
        self.assertIsNone(d.result_name)
        self.assertEqual(d.body, [])
        self.assertTrue(items[4].is_proc)
        self.assertEqual(items[4].ret_type, None)
        self.assertTrue(items[5].forward)
        self.assertEqual(items[5].body, [])
        op = items[6]
        self.assertTrue(op.is_operator)
        self.assertEqual(op.operator, "*")
        self.assertEqual(op.name, "operator:*")
        self.assertEqual([p.name for p in op.params], ["col", "num"])
        self.assertTrue(items[7].dynamic)

    def test_global_and_const_var_and_noop_semicolon(self):
        src = """
        const integer: C is 1;
        var integer: g, h is 2;
        var string: s;
        global
          var boolean: flag is TRUE;
        end global;
        """
        items = items_of(src)
        self.assertEqual(len(items), 5)
        self.assertTrue(items[0].const)
        self.assertEqual(items[1].name, "g")
        self.assertEqual(items[2].name, "h")
        self.assertIsNone(items[3].init)
        self.assertEqual(items[4].name, "flag")


class TestIncludes(unittest.TestCase):
    def test_resolve_and_stdlib_skip_and_guards(self):
        with tempfile.TemporaryDirectory() as td:
            os.makedirs(os.path.join(td, "inc"))
            with open(os.path.join(td, "inc.s7i"), "w", encoding="utf-8") as f:
                f.write("include \"inc/leafa.s7i\";\ninclude \"seed7_05.s7i\";\n"
                        "var integer: fromInc is 1;\n")
            with open(os.path.join(td, "inc", "leafa.s7i"), "w", encoding="utf-8") as f:
                f.write("var integer: leaf is 2;\ninclude \"../main.sd7\";\n")
            with open(os.path.join(td, "main.sd7"), "w", encoding="utf-8") as f:
                f.write('$ include "inc.s7i";\nconst integer: mainConst is 3;\n'
                        'include "inc.s7i";\n')
            prog = parse_file(os.path.join(td, "main.sd7"),
                              include_dirs=[td], stdlib_files={"seed7_05.s7i"})
            self.assertEqual([i.name for i in prog.items], ["leaf", "fromInc", "mainConst"])
            self.assertIn("seed7_05.s7i", prog.stdlib_includes)
            self.assertIn("seed7_05.s7i", prog.includes)
            self.assertIn("inc.s7i", prog.includes)
            self.assertEqual(len([p for p in prog.included_files if p.endswith("inc.s7i")]), 1)
            self.assertEqual(prog.source_path, os.path.join(td, "main.sd7"))

    def test_resolve_includes_false_records_only(self):
        prog = parse_source('include "a.s7i";\nvar integer: x is 1;\n',
                            include_dirs=[], resolve_includes=False)
        self.assertEqual(prog.includes, ["a.s7i"])
        self.assertEqual(prog.included_files, [])
        self.assertEqual(len(prog.items), 1)

    def test_non_stdlib_include_from_path_dir_even_if_virtual(self):
        with tempfile.TemporaryDirectory() as td:
            with open(os.path.join(td, "helper.s7i"), "w", encoding="utf-8") as f:
                f.write("const integer: H is 7;\n")
            src = 'include "helper.s7i";\nconst integer: X is 8;\n'
            prog = parse_source(src, path=os.path.join(td, "virtual.sd7"),
                                resolve_includes=True, stdlib_files=set())
            self.assertEqual([i.name for i in prog.items], ["H", "X"])

    def test_missing_include_raises_parse_error(self):
        with tempfile.TemporaryDirectory() as td:
            with self.assertRaises(ParseError) as cm:
                parse_source('include "missing.s7i";\n', path=os.path.join(td, "x.sd7"),
                             include_dirs=[td], resolve_includes=True, stdlib_files=set())
            self.assertEqual(cm.exception.path, os.path.join(td, "x.sd7"))
            self.assertEqual(cm.exception.line, 1)
            self.assertIn("missing.s7i", cm.exception.message)


class TestErrors(unittest.TestCase):
    def test_parse_error_has_position(self):
        with self.assertRaises(ParseError) as cm:
            parse_source("const integer: x is ;\n", path="bad.sd7")
        e = cm.exception
        self.assertEqual(e.path, "bad.sd7")
        self.assertEqual(e.line, 1)
        self.assertGreater(e.column, 0)
        self.assertIn("bad.sd7:1:", str(e))


if __name__ == "__main__":
    unittest.main()
