"""Recursive descent + precedence-climbing parser for Seed7."""
from __future__ import annotations

import copy as _copy
import dataclasses as _dataclasses
import os
from typing import Optional

from .ast import (
    ArrayGen, ArrayLit, AssertStmt, AssignStmt, AtAssignStmt, Binary, BlockStmt, Call,
    CaseStmt, ExprStmt, Field, ForStmt, FuncDecl, GroupExpr, HashEntry, IfStmt, Index, Literal, Name,
    NoopStmt, Param, Program, RaiseStmt, RangeExpr, RepeatStmt, ReturnStmt, SetLit,
    Slice, Ternary, TypeDecl, TypeRef, Unary, VarDecl, WhileStmt,
)
from .errors import ParseError
from .lexer import Token, tokenize

__all__ = ["parse_source", "parse_file", "ParseError"]

# ---------------------------------------------------------------- stdlib names

_FALLBACK_STDLIB = {
    "seed7_05.s7i", "syntax.s7i", "float.s7i", "math.s7i", "array.s7i", "bigint.s7i",
    "bigrat.s7i", "bin32.s7i", "bin64.s7i", "bitset.s7i", "bitdata.s7i", "bytedata.s7i",
    "char.s7i", "cc_conf.s7i", "clock.s7i", "complex.s7i", "console.s7i", "duration.s7i",
    "environment.s7i", "file.s7i", "fileutil.s7i", "getf.s7i", "gethttp.s7i",
    "gethttps.s7i", "hash.s7i", "hashsetof.s7i", "integer.s7i", "iobuffer.s7i",
    "keybd.s7i", "msgdigest.s7i", "osfiles.s7i", "propertyfile.s7i", "random.s7i",
    "rational.s7i", "scanfile.s7i", "scanstri.s7i", "set.s7i", "shell.s7i", "sockbase.s7i",
    "socket.s7i", "stdio.s7i", "string.s7i", "strifile.s7i", "text.s7i", "time.s7i",
    "utf8.s7i", "wrinum.s7i", "tar.s7i", "zip.s7i", "gzip.s7i", "draw.s7i", "forloop.s7i",
    "stdfont8.s7i", "sha256.s7i", "ref_list.s7i", "reference.s7i", "boolean.s7i",
    "enable_io.s7i", "smtp.s7i", "listener.s7i", "json.s7i", "csv.s7i", "ini.s7i",
    "unicode.s7i", "regex.s7i", "dir.s7i", "category.s7i", "typedef.s7i", "ut8file.s7i",
    "strings.s7i", "basic.s7i", "time_zone.s7i", "chartype.s7i",
}
_STDLIB_CACHE: Optional[set] = None


def _default_stdlib() -> set:
    global _STDLIB_CACHE
    if _STDLIB_CACHE is not None:
        return _STDLIB_CACHE
    here = os.path.dirname(os.path.abspath(__file__))
    starts = [here, os.getcwd()]
    for start in starts:
        d = start
        while True:
            cand = os.path.join(d, "references", "seed7", "lib")
            if os.path.isdir(cand):
                _STDLIB_CACHE = set(os.listdir(cand)) | _FALLBACK_STDLIB
                return _STDLIB_CACHE
            parent = os.path.dirname(d)
            if parent == d:
                break
            d = parent
    _STDLIB_CACHE = set(_FALLBACK_STDLIB)
    return _STDLIB_CACHE


def _type_text(tr) -> str:
    kind = getattr(tr, "kind", "named")
    if kind == "named":
        return str(getattr(tr, "name", "") or getattr(tr, "raw", "") or "")
    if kind == "array":
        inner = _type_text(getattr(tr, "elem", None)) if getattr(tr, "elem", None) is not None else "?"
        idx = getattr(tr, "index", None)
        if idx is not None and getattr(idx, "kind", "") != "unknown":
            return f"array [{_type_text(idx)}] {inner}"
        return f"array {inner}"
    if kind == "set":
        inner = _type_text(getattr(tr, "elem", None)) if getattr(tr, "elem", None) is not None else "?"
        return f"set of {inner}"
    if kind == "hash":
        k = _type_text(getattr(tr, "key", None)) if getattr(tr, "key", None) is not None else "?"
        v = _type_text(getattr(tr, "elem", None)) if getattr(tr, "elem", None) is not None else "?"
        return f"hash [{k}] {v}"
    return str(getattr(tr, "raw", "") or kind)


def _substitute_type_param(node, param: str, actual, actual_text: str):
    if isinstance(node, TypeRef) and node.kind == "named" and node.name == param:
        return _copy.deepcopy(actual)
    if isinstance(node, Name) and node.name == param:
        return Name(name=actual_text, line=node.line, col=node.col)
    if isinstance(node, list):
        return [_substitute_type_param(x, param, actual, actual_text) for x in node]
    if isinstance(node, tuple):
        return tuple(_substitute_type_param(x, param, actual, actual_text) for x in node)
    if _dataclasses.is_dataclass(node) and not isinstance(node, type):
        for f in _dataclasses.fields(node):
            try:
                setattr(node, f.name, _substitute_type_param(getattr(node, f.name), param, actual, actual_text))
            except Exception:
                pass
        return node
    return node


def _instantiate_decl(decl, param: str, actual):
    cloned = _copy.deepcopy(decl)
    return _substitute_type_param(cloned, param, actual, _type_text(actual))


# ---------------------------------------------------------------- operator tables

# op -> (level, assoc) ; assoc: L left, R right, N non-assoc (treated as left)
_SYM_BIN = {
    "**": (4, "R"), "!": (4, "L"),
    "*": (6, "L"), "/": (6, "L"), "<<": (6, "L"), ">>": (6, "L"),
    "+": (7, "L"), "-": (7, "L"),
    "&": (10, "L"), "><": (11, "L"), "|": (11, "L"),
    "=": (12, "N"), "<>": (12, "N"), "<": (12, "N"), ">": (12, "N"),
    "<=": (12, "N"), ">=": (12, "N"),
    "<&": (18, "L"),
}
_WORD_BIN = {
    "conv": (1, "R"), "varConv": (1, "R"), "cast": (1, "R"), "parse": (1, "R"),
    "div": (6, "L"), "rem": (6, "L"), "mdiv": (6, "L"), "ceilDiv": (6, "L"),
    "divRem": (6, "L"), "mod": (6, "L"),
    "times": (8, "R"), "mult": (8, "L"), "find": (8, "L"),
    "in": (12, "N"),
    "and": (14, "L"), "or": (15, "L"), "xor": (15, "L"),
    "val": (16, "L"), "radix": (16, "L"), "RADIX": (16, "L"), "digits": (16, "L"),
    "sci": (16, "L"),
    "exp": (17, "L"), "lpad": (17, "L"), "rpad": (17, "L"), "lpad0": (17, "L"),
}
_ASSIGN_OPS = {":=", "+:=", "-:=", "*:=", "/:=", "<<:=", ">>:=", "&:=", "><:=", "|:="}
_STMT_END = {"end", "elsif", "else", "until", "when", "otherwise", "catch", "exception"}
_RESERVED = {
    "end", "elsif", "else", "then", "do", "until", "when", "otherwise", "catch",
    "exception", "begin", "local", "is", "of", "range", "to", "downto",
    "step", "if", "while", "repeat", "for", "case", "block", "return", "raise",
    "assert", "const", "var", "func", "proc", "include", "global",
}
_BIGNUM_MIN = -(1 << 63)


def expr_text(e) -> str:
    """Best-effort Seed7 spelling of an expression (for TypeRef.raw)."""
    if e is None:
        return ""
    if isinstance(e, Name):
        return e.name
    if isinstance(e, Literal):
        if e.kind == "string":
            return '"' + str(e.value) + '"'
        if e.kind == "char":
            return "'" + str(e.value) + "'"
        if e.kind == "bool":
            return "TRUE" if e.value else "FALSE"
        return str(e.value)
    if isinstance(e, Unary):
        return f"{e.op}{expr_text(e.expr)}"
    if isinstance(e, Binary):
        return f"{expr_text(e.left)} {e.op} {expr_text(e.right)}"
    if isinstance(e, Field):
        return f"{expr_text(e.base)}.{e.name}"
    if isinstance(e, Call):
        return f"{e.name}({', '.join(expr_text(a) for a in e.args)})"
    if isinstance(e, Index):
        return f"{expr_text(e.base)}[{expr_text(e.index)}]"
    if isinstance(e, Slice):
        if e.kind == "..":
            return f"{expr_text(e.base)}[{'' if e.start is None else expr_text(e.start)}..{'' if e.end is None else expr_text(e.end)}]"
        return f"{expr_text(e.base)}[{expr_text(e.start)} {e.kind} {expr_text(e.length)}]"
    if isinstance(e, Ternary):
        return f"{expr_text(e.cond)} ? {expr_text(e.then_expr)} : {expr_text(e.else_expr)}"
    if isinstance(e, RangeExpr):
        return f"{expr_text(e.start)}..{expr_text(e.end)}"
    return "?"


# ---------------------------------------------------------------- include context

class _Context:
    def __init__(self, include_dirs, resolve, stdlib, top: Program):
        self.include_dirs = list(include_dirs or [])
        self.resolve = resolve
        self.stdlib = stdlib
        self.top = top
        self.seen: set[str] = set()

    def handle_include(self, name: str, tok: Token, from_path: str) -> list:
        top = self.top
        base = os.path.basename(name)
        if name not in top.includes:
            top.includes.append(name)
        # cc_conf.s7i is parsed (not skipped): s7c.sd7 needs its real
        # ccConf global and config functions.
        if base in self.stdlib and base != "cc_conf.s7i":
            if name not in top.stdlib_includes:
                top.stdlib_includes.append(name)
            return []
        if not self.resolve:
            return []
        found = None
        cands = []
        if from_path and from_path != "<string>":
            cands.append(os.path.dirname(os.path.abspath(from_path)))
        cands.extend(self.include_dirs)
        cands.append(os.getcwd())
        for d in cands:
            p = os.path.join(d, name)
            if os.path.isfile(p):
                found = os.path.realpath(p)
                break
        if found is None:
            raise ParseError(
                f"cannot find include file '{name}' (searched: {', '.join(cands)})",
                from_path, tok.line, tok.col)
        if found in self.seen:
            return []
        self.seen.add(found)
        top.included_files.append(found)
        with open(found, encoding="utf-8-sig") as fh:
            text = fh.read()
        sub = Parser(tokenize(text, found), found, self)
        items: list = []
        sub.parse_items(items, top_level=True)
        return items


# ---------------------------------------------------------------- parser

class Parser:
    def __init__(self, toks: list[Token], path: str, ctx: _Context):
        self.toks = toks
        self.i = 0
        self.path = path
        self.ctx = ctx
        if not hasattr(ctx, "templates"):
            ctx.templates = {}
        self.templates = ctx.templates
        self._nested_stack: list[list] = []
        self._local_stack: list[list] = []

    # ---- token helpers
    @property
    def tok(self) -> Token:
        return self.toks[self.i]

    def peek(self, k: int = 1) -> Token:
        return self.toks[min(self.i + k, len(self.toks) - 1)]

    def advance(self) -> Token:
        t = self.toks[self.i]
        if t.kind != "eof":
            self.i += 1
        return t

    def at_id(self, *names) -> bool:
        t = self.toks[self.i]
        return t.kind == "id" and t.value in names

    def at_op(self, *ops) -> bool:
        t = self.toks[self.i]
        return t.kind == "op" and t.value in ops

    def error(self, msg: str, tok: Token | None = None):
        tok = tok or self.tok
        raise ParseError(f"{msg} (found {tok.describe()})", self.path, tok.line, tok.col)

    def expect_id(self, name: str) -> Token:
        if not self.at_id(name):
            self.error(f"expected '{name}'")
        return self.advance()

    def expect_op(self, op: str) -> Token:
        if not self.at_op(op):
            self.error(f"expected '{op}'")
        return self.advance()

    def ident(self, what: str = "identifier") -> Token:
        t = self.tok
        if t.kind != "id":
            self.error(f"expected {what}")
        return self.advance()

    def prev_is_end(self) -> bool:
        if self.i < 2:
            return False
        a, b = self.toks[self.i - 2], self.toks[self.i - 1]
        return a.kind == "id" and a.value == "end" and b.kind == "id"

    def end_item(self):
        """Statement / declaration separator."""
        if self.at_op(";"):
            self.advance()
            return
        t = self.tok
        if t.kind == "eof" or self.prev_is_end():
            return
        if t.kind == "id" and t.value in _STMT_END:
            return
        if t.kind == "id" and t.value in ("begin", "local", "result"):
            return
        self.error("expected ';'")

    # ---- program / items
    def parse_items(self, items: list, top_level: bool = False, until_end_global: bool = False):
        while True:
            while self.at_op(";"):
                self.advance()
            t = self.tok
            if t.kind == "eof":
                if until_end_global:
                    self.error("expected 'end global'")
                return
            if until_end_global and self.at_id("end"):
                return
            self.parse_top_item(items)

    def parse_top_item(self, items: list):
        t = self.tok
        if t.kind == "op" and t.value == "$":
            self.advance()
            kw = self.tok
            if kw.kind == "id" and kw.value == "include":
                self.advance()
                self.parse_include(items)
                return
            self.skip_to_semi()
            return
        if t.kind != "id":
            self.error("expected declaration")
        v = t.value
        if v == "include":
            self.advance()
            self.parse_include(items)
        elif v == "global":
            self.advance()
            self.parse_items(items, until_end_global=True)
            self.expect_id("end")
            self.expect_id("global")
            self.end_item()
        elif v in ("const", "var"):
            # Generic test/template declarations (`const proc: DECLARE_... (in type: T) ...`)
            # are macro templates whose generated helper functions are provided as
            # runtime-aware intrinsics in the backend.
            if (v == "const" and self.peek().kind == "id" and self.peek().value == "proc"
                    and self.peek_n(3).kind == "id"
                    and str(self.peek_n(3).value).startswith("DECLARE_")
                    and str(self.peek_n(3).value) != "DECLARE_CHECK_PARSE_JSON"):
                self.skip_template_decl()
                return
            # Generic template declaration with a single type parameter:
            # `const proc: NAME (in type: T) is func begin <nested decls> end func;`
            # Register it for instantiation by NAME(actualType) invocations.
            if v == "const" and self._at_template_decl():
                decls: list = []
                self.parse_decl(decls)
                self.end_item()
                fd = decls[0]
                if fd.params:
                    self.templates[fd.name] = (fd.params[0].name, list(fd.nested or []))
                return
            self.parse_decl(items)
            self.end_item()
        elif v in self.templates and self.peek().kind == "op" and self.peek().value == "(":
            # Template instantiation: NAME(actualType);
            self.advance()
            self.expect_op("(")
            actual = self.parse_type()
            self.expect_op(")")
            param, nested = self.templates[v]
            for decl in nested:
                items.append(_instantiate_decl(decl, param, actual))
            self.end_item()
        elif v in ("func", "proc"):
            items.append(self.parse_func(t))
            self.end_item()
        elif v in ("syntax", "system"):
            self.skip_to_semi()
        elif v in ("declare_json_serde", "type_implements_interface", "enable_output",
                   "enable_input", "enable_io"):
            # Library macro invocation whose arguments may contain type expressions
            # (e.g. declare_json_serde(array string)); the runtime already provides
            # the corresponding functionality or ignores the platform registration.
            self.skip_to_semi()
        elif v.startswith("DECLARE_"):
            self.skip_to_semi()
        else:
            # Seed7 allows top-level statements (initialization assignments and
            # library macro invocations such as enable_output(...)).
            st = self.parse_stmt()
            items.append(st)
            self.end_item()

    def peek_n(self, k: int):
        return self.peek(k)

    def _at_template_decl(self) -> bool:
        # At `const`: matches `const proc : NAME ( in type :`
        return (
            self.peek().kind == "id" and self.peek().value == "proc"
            and self.peek(2).kind == "op" and self.peek(2).value == ":"
            and self.peek(3).kind == "id"
            and self.peek(4).kind == "op" and self.peek(4).value == "("
            and self.peek(5).kind == "id" and self.peek(5).value == "in"
            and self.peek(6).kind == "id" and self.peek(6).value == "type"
            and self.peek(7).kind == "op" and self.peek(7).value == ":"
        )

    def skip_template_decl(self):
        # Scan from `const` to the matching outer `end func;`, tracking nested funcs.
        depth = 0
        seen_is_func = False
        while self.tok.kind != "eof":
            t = self.advance()
            if t.kind == "id" and t.value == "func":
                # `is func` opens a function body; a header like `const proc: ... is func`
                if seen_is_func:
                    depth += 1
                    seen_is_func = False
            elif t.kind == "id" and t.value == "is":
                seen_is_func = True
            elif t.kind == "id" and t.value == "end" and self.at_id("func"):
                self.advance()
                depth -= 1
                if depth <= 0:
                    if self.at_op(";"):
                        self.advance()
                    return
            elif t.kind != "id":
                seen_is_func = False
        return

    def skip_to_semi(self):
        while self.tok.kind != "eof" and not self.at_op(";"):
            self.advance()
        if self.at_op(";"):
            self.advance()

    def parse_include(self, items: list):
        t = self.tok
        if t.kind != "str":
            self.error("expected include file name string")
        self.advance()
        items.extend(self.ctx.handle_include(t.value, t, self.path))
        self.end_item()

    # ---- declarations
    def parse_decl(self, items: list):
        """const/var declaration (top level, local, struct field)."""
        kw = self.advance()
        is_const = kw.value == "const"
        if is_const and self.at_id("func", "proc"):
            items.append(self.parse_func(kw))
            return
        if is_const and self.at_id("varfunc"):
            items.append(self.parse_varfunc(kw))
            return
        if is_const and self.at_id("type") and self.peek().kind == "op" and self.peek().value == ":":
            items.append(self.parse_type_decl(kw))
            return
        if is_const and self._looks_like_typed_func():
            ret = self.parse_type()
            self.expect_op(":")
            name_tok = self.ident("function name")
            elements = [("sym", name_tok)]
            while not self.at_id("is"):
                tk = self.tok
                if tk.kind == "op" and tk.value == "(":
                    elements.append(("group", self.parse_param_group()))
                elif tk.kind == "op" and tk.value == ";":
                    self.advance()  # ';' separator before 'is' (e.g. in mahjong.sd7)
                elif tk.kind in ("id", "op") and not (tk.kind == "op" and tk.value in (";", ")")):
                    elements.append(("sym", tk))
                    self.advance()
                else:
                    self.error("expected function name, parameters or 'is'")
            name, params, is_op, op = self._interpret_signature(elements)
            d = FuncDecl(name=name, is_proc=False, ret_type=ret, params=params,
                         is_operator=is_op, operator=op, line=kw.line, col=kw.col)
            self.expect_id("is")
            self._nested_stack.append([])
            self._local_stack.append([])
            try:
                self.parse_func_body(d)
            finally:
                d.nested = self._nested_stack.pop()
                d.locals.extend(self._local_stack.pop())
            items.append(d)
            return
        items.extend(self.parse_var_decls(kw, is_const))

    def _looks_like_typed_func(self) -> bool:
        # `const TYPE: name (params) is ...` shorthand function declaration.
        save = self.i
        try:
            self.parse_type()
            if not self.at_op(":"):
                self.i = save
                return False
            self.advance()
            if self.tok.kind != "id":
                self.i = save
                return False
            self.advance()
            result = self.at_op("(")
            self.i = save
            return result
        except Exception:
            self.i = save
            return False

    def _decl_name(self) -> Token:
        # `(attr TYPE).value` declares the default value of TYPE.
        if self.at_op("("):
            start = self.tok
            self.advance()
            self.expect_id("attr")
            aty = _type_text(self.parse_type())
            self.expect_op(")")
            self.expect_op(".")
            attr = self.ident("attribute name").value
            return Token("id", f"{aty}.{attr}", start.line, start.col)
        return self.ident("variable name")

    def parse_var_decls(self, kw: Token, is_const: bool) -> list:
        ty = self.parse_type()
        self.expect_op(":")
        names = [self._decl_name()]
        while self.at_op(","):
            self.advance()
            names.append(self._decl_name())
        init = None
        is_default = False
        is_forward = False
        if self.at_id("is"):
            self.advance()
            if self.at_id("forward"):
                self.advance()
                is_forward = True
            elif self.at_id("default"):
                self.advance()
                is_default = True
            else:
                init = self.parse_expr()
        return [
            VarDecl(name=n.value, type=ty, init=init, const=is_const, is_default=is_default,
                    is_forward=is_forward, line=n.line, col=n.col)
            for n in names
        ]

    def parse_type_decl(self, kw: Token) -> TypeDecl:
        self.expect_id("type")
        self.expect_op(":")
        name = self.ident("type name")
        self.expect_id("is")
        if self.at_id("forward"):
            self.advance()
            return TypeDecl(name=name.value, type=TypeRef(kind="unknown", raw="forward"),
                            line=kw.line, col=kw.col)
        ty = self.parse_type()
        d = TypeDecl(name=name.value, type=ty, line=kw.line, col=kw.col)
        if ty.kind == "struct":
            d.struct_fields = list(ty.fields)
            d.is_new_struct = True
        elif ty.kind == "named" and ty.name == "enum":
            d.enum_values = list(getattr(ty, "_enum_values", []))
        return d

    # ---- types
    def parse_type(self) -> TypeRef:
        t = self.tok
        if t.kind != "id":
            self.error("expected type")
        v = t.value
        line, col = t.line, t.col
        if v == "array":
            self.advance()
            index = None
            raw_idx = ""
            if self.at_op("["):
                self.advance()
                e = self.parse_expr()
                if self.at_op(".."):
                    self.advance()
                    hi = None
                    if not self.at_op("]"):
                        hi = self.parse_expr()
                    index = TypeRef(kind="subrange", low=e, high=hi, line=line, col=col,
                                    raw=f"{expr_text(e)}..{expr_text(hi)}")
                elif isinstance(e, Name):
                    index = TypeRef(kind="named", name=e.name, raw=e.name, line=e.line, col=e.col)
                else:
                    index = TypeRef(kind="unknown", raw=expr_text(e), line=line, col=col)
                self.expect_op("]")
                raw_idx = f" [{index.raw}]"
            elem = self.parse_type()
            return TypeRef(kind="array", elem=elem, index=index, line=line, col=col,
                           raw=f"array{raw_idx} {elem.raw}")
        if v == "hash":
            self.advance()
            self.expect_op("[")
            key = self.parse_type()
            self.expect_op("]")
            elem = self.parse_type()
            return TypeRef(kind="hash", key=key, elem=elem, line=line, col=col,
                           raw=f"hash [{key.raw}] {elem.raw}")
        if v == "set":
            self.advance()
            self.expect_id("of")
            elem = self.parse_type()
            return TypeRef(kind="set", elem=elem, line=line, col=col, raw=f"set of {elem.raw}")
        if v in ("ptr", "ref", "func", "varfunc") and not (
                self.peek().kind == "op" and self.peek().value in (":", ",", ")")):
            self.advance()
            elem = self.parse_type()
            return TypeRef(kind="named", name=v, elem=elem, line=line, col=col,
                           raw=f"{v} {elem.raw}")
        if v == "subrange":
            self.advance()
            lo = self.parse_binary(11)
            self.expect_op("..")
            hi = self.parse_binary(11)
            return TypeRef(kind="subrange", low=lo, high=hi, line=line, col=col,
                           raw=f"{expr_text(lo)}..{expr_text(hi)}")
        if v == "subtype":
            self.advance()
            base = self.parse_type()
            return TypeRef(kind="named", name="subtype", elem=base, line=line, col=col,
                           raw=f"subtype {base.raw}")
        if v in ("new", "sub"):
            return self.parse_new_type()
        self.advance()
        if self.at_op("("):
            self.advance()
            args = []
            if not self.at_op(")"):
                while True:
                    args.append(self.parse_type())
                    if self.at_op(","):
                        self.advance()
                        continue
                    break
            self.expect_op(")")
            raw = f"{v}({', '.join(a.raw for a in args)})"
            elem = args[0] if len(args) == 1 else None
            return TypeRef(kind="named", name=raw, raw=raw, elem=elem, line=line, col=col)
        return TypeRef(kind="named", name=v, line=line, col=col, raw=v)

    def parse_new_type(self) -> TypeRef:
        t = self.advance()  # new | sub
        line, col = t.line, t.col
        base = None
        if self.tok.kind == "id" and self.tok.value not in ("struct", "enum", "interface", "class"):
            base = self.advance().value
        if self.at_id("struct"):
            self.advance()
            fields: list = []
            while True:
                while self.at_op(";"):
                    self.advance()
                if self.at_id("end"):
                    break
                if self.at_id("var", "const"):
                    self.parse_decl(fields)
                    self.end_item()
                else:
                    self.error("expected struct field declaration or 'end struct'")
            self.expect_id("end")
            self.expect_id("struct")
            return TypeRef(kind="struct", fields=fields, line=line, col=col,
                           raw="struct" if base is None else f"{t.value} {base} struct")
        if self.at_id("enum"):
            self.advance()
            vals: list[str] = []
            while not self.at_id("end"):
                vals.append(self.ident("enum value").value)
                if self.at_op(","):
                    self.advance()
                elif not self.at_id("end"):
                    self.error("expected ',' or 'end enum'")
            self.expect_id("end")
            self.expect_id("enum")
            ty = TypeRef(kind="named", name="enum", line=line, col=col, raw="enum")
            ty._enum_values = vals  # type: ignore[attr-defined]
            return ty
        if self.at_id("interface", "class"):
            kind = self.advance().value
            if kind == "class":
                while not self.at_id("end"):
                    if self.tok.kind == "eof":
                        self.error("expected 'end class'")
                    self.advance()
                self.expect_id("end")
                self.expect_id("class")
            return TypeRef(kind="unknown", raw=kind, line=line, col=col)
        self.error("expected 'struct', 'enum' or 'interface' after 'new'")

    # ---- functions
    def parse_param_group(self) -> list:
        self.expect_op("(")
        params = []
        if not self.at_op(")"):
            while True:
                params.append(self.parse_param())
                if self.at_op(","):
                    self.advance()
                    continue
                break
        self.expect_op(")")
        return params

    def parse_param(self) -> Param:
        t = self.tok
        mode = "in"
        explicit_mode = False
        if t.kind == "id" and t.value in ("in", "inout", "out", "ref", "val", "attr", "var", "const"):
            explicit_mode = True
            self.advance()
            mode = t.value
            if mode == "in" and self.at_id("var"):
                self.advance()
                mode = "in var"
            elif mode == "var":
                mode = "inout"
            elif mode == "const":
                mode = "in"
        ty = self.parse_type()
        name = ""
        if self.at_op(":"):
            self.advance()
            name = self.ident("parameter name").value
        elif mode != "attr":
            if not explicit_mode:
                # Bare marker parameter (e.g. RANGE_CHECK, SINGLE, BE):
                # a single identifier without mode/type/name separator.
                mname = getattr(ty, "name", "") or getattr(ty, "raw", "") or ""
                return Param(name=mname, mode="marker", type=ty, line=t.line, col=t.col)
            self.error("expected ':' and parameter name")
        default = None
        if self.at_id("is"):
            self.advance()
            default = self.parse_expr()
        return Param(name=name, mode=mode, type=ty, default=default, line=t.line, col=t.col)

    def parse_func(self, kw: Token) -> FuncDecl:
        t = self.advance()  # func | proc
        is_proc = t.value == "proc"
        ret_type = None
        if not is_proc:
            ret_type = self.parse_type()
        self.expect_op(":")
        elements: list = []
        while not self.at_id("is"):
            tk = self.tok
            if tk.kind == "op" and tk.value == "(":
                elements.append(("group", self.parse_param_group()))
            elif tk.kind == "op" and tk.value == ";":
                self.advance()  # ';' separator before 'is' (e.g. in mahjong.sd7)
            elif tk.kind in ("id", "op") and not (tk.kind == "op" and tk.value in (";", ")")):
                elements.append(("sym", tk))
                self.advance()
            else:
                self.error("expected function name, parameters or 'is'")
        if not elements:
            self.error("expected function name")
        name, params, is_op, op = self._interpret_signature(elements)
        d = FuncDecl(name=name, is_proc=is_proc, ret_type=ret_type, params=params,
                     is_operator=is_op, operator=op, line=kw.line, col=kw.col)
        self.expect_id("is")
        self._nested_stack.append([])
        self._local_stack.append([])
        try:
            self.parse_func_body(d)
        finally:
            d.nested = self._nested_stack.pop()
            d.locals.extend(self._local_stack.pop())
        return d

    def parse_varfunc(self, kw: Token) -> FuncDecl:
        # `const varfunc RET: (PARAMS).field is DYNAMIC;` declares a
        # variable function (getter/setter pair) for interface field
        # access. Field access on interface-typed values lowers to
        # dynamic field_get/field_cell, so the declaration only needs
        # to parse into a (dynamic) FuncDecl.
        self.advance()  # varfunc
        ret_type = self.parse_type()
        self.expect_op(":")
        elements: list = []
        while not self.at_id("is"):
            tk = self.tok
            if tk.kind == "op" and tk.value == "(":
                elements.append(("group", self.parse_param_group()))
            elif tk.kind in ("id", "op") and not (tk.kind == "op" and tk.value in (";", ")")):
                elements.append(("sym", tk))
                self.advance()
            else:
                self.error("expected varfunc name, parameters or 'is'")
        if not elements:
            self.error("expected varfunc name")
        name, params, is_op, op = self._interpret_signature(elements)
        d = FuncDecl(name=name, is_proc=False, ret_type=ret_type, params=params,
                     is_operator=is_op, operator=op, line=kw.line, col=kw.col)
        self.expect_id("is")
        self._nested_stack.append([])
        self._local_stack.append([])
        try:
            self.parse_func_body(d)
        finally:
            d.nested = self._nested_stack.pop()
            d.locals.extend(self._local_stack.pop())
        return d

    def _interpret_signature(self, elements):
        syms = [e[1] for e in elements if e[0] == "sym"]
        groups = [e for e in elements if e[0] == "group"]
        params = [p for g in groups for p in g[1]]
        if elements[0][0] == "sym":
            first = elements[0][1]
            if first.kind == "op" and len(syms) == 1:
                return f"operator:{first.value}", params, True, first.value
            return " ".join(str(s.value) for s in syms), params, False, None
        # begins with a parameter group
        if len(syms) == 1:
            s = syms[0]
            return f"operator:{s.value}", params, True, s.value
        if not syms:
            self.error("malformed function signature")
        return " ".join(str(s.value) for s in syms), params, False, None

    def parse_func_body(self, d: FuncDecl):
        t = self.tok
        if self.at_id("forward"):
            self.advance()
            d.forward = True
            return
        if self.at_id("DYNAMIC"):
            self.advance()
            d.dynamic = True
            return
        if self.at_id("action"):
            self.advance()
            t = self.tok
            if t.kind != "str":
                self.error("expected action name string")
            self.advance()
            d.action = t.value
            return
        if self.at_id("func"):
            self.advance()
            if self.at_id("result"):
                self.advance()
                if self.at_id("var", "const"):
                    self.advance()
                    ty = self.parse_type()
                    self.expect_op(":")
                    nm = self.ident("result variable name")
                    d.result_name = nm.value
                    d.result_type = ty
                    if self.at_id("is"):
                        self.advance()
                        d.result_init = self.parse_expr()
                    self.end_item()
                else:
                    d.result_name = "__result"
                    d.result_type = d.ret_type
                    if self.at_id("return"):  # `result return expr;`
                        pass
            if self.at_id("local"):
                self.advance()
                while not self.at_id("begin"):
                    if self.at_id("var", "const"):
                        if (self.at_id("const") and self.peek().kind == "id"
                                and self.peek().value in ("func", "proc")) or (
                                self.at_id("const") and self.peek().kind == "id"
                                and self.peek().value == "type"
                                and self.peek(2).kind == "op" and self.peek(2).value == ":"):
                            self.parse_decl(self._nested_stack[-1])
                        else:
                            self.parse_local_decl(d.locals)
                        self.end_item()
                    elif self.at_op(";"):
                        self.advance()
                    else:
                        self.error("expected local declaration or 'begin'")
            self.expect_id("begin")
            d.body = self.parse_stmts()
            self.expect_id("end")
            self.expect_id("func")
            return
        if self.at_id("return"):
            st = self.parse_stmt()
            if not d.is_proc:
                d.result_name = "__result"
                d.result_type = d.ret_type
            d.body = [st]
            return
        e = self.parse_expr()
        if d.is_proc:
            d.body = [self._expr_to_stmt(e)]
        else:
            d.result_name = "__result"
            d.result_type = d.ret_type
            d.body = [ReturnStmt(value=e, line=e.line, col=e.col)]

    def parse_local_decl(self, out: list):
        kw = self.advance()
        out.extend(self.parse_var_decls(kw, kw.value == "const"))

    # ---- statements
    def parse_stmts(self) -> list:
        out: list = []
        while True:
            while self.at_op(";"):
                self.advance()
            t = self.tok
            if t.kind == "eof":
                break
            if t.kind == "id" and t.value in _STMT_END:
                break
            out.append(self.parse_stmt())
            self.end_item()
        return out

    def _end(self, what: str):
        self.expect_id("end")
        self.expect_id(what)

    def parse_stmt(self):
        t = self.tok
        line, col = t.line, t.col
        if t.kind == "id":
            v = t.value
            if v in ("const", "var") and self._nested_stack:
                # Nested declaration inside a function body: function/type
                # declarations are hoisted onto the enclosing FuncDecl,
                # variable declarations become additional locals.
                tmp: list = []
                self.parse_decl(tmp)
                for node in tmp:
                    if isinstance(node, (FuncDecl, TypeDecl)):
                        self._nested_stack[-1].append(node)
                    else:
                        self._local_stack[-1].append(node)
                return NoopStmt(line=line, col=col)
            if v == "if":
                self.advance()
                branches = []
                cond = self.parse_expr()
                self.expect_id("then")
                branches.append((cond, self.parse_stmts()))
                else_body = None
                while True:
                    if self.at_id("elsif"):
                        self.advance()
                        c = self.parse_expr()
                        self.expect_id("then")
                        branches.append((c, self.parse_stmts()))
                    elif self.at_id("else"):
                        self.advance()
                        else_body = self.parse_stmts()
                    else:
                        break
                self._end("if")
                return IfStmt(branches=branches, else_body=else_body, line=line, col=col)
            if v == "while":
                self.advance()
                cond = self.parse_expr()
                self.expect_id("do")
                body = self.parse_stmts()
                self._end("while")
                return WhileStmt(cond=cond, body=body, line=line, col=col)
            if v == "repeat":
                self.advance()
                body = self.parse_stmts()
                self.expect_id("until")
                cond = self.parse_expr()
                return RepeatStmt(body=body, cond=cond, line=line, col=col)
            if v == "for":
                return self.parse_for()
            if v == "case":
                return self.parse_case()
            if v == "block":
                return self.parse_block()
            if v == "return":
                self.advance()
                val = None
                nt = self.tok
                if not (nt.kind == "eof" or (nt.kind == "op" and nt.value == ";")
                        or (nt.kind == "id" and nt.value in _STMT_END)):
                    val = self.parse_expr()
                return ReturnStmt(value=val, line=line, col=col)
            if v == "raise":
                self.advance()
                return RaiseStmt(exception=self.parse_expr(), line=line, col=col)
            if v == "assert":
                self.advance()
                return AssertStmt(cond=self.parse_expr(), line=line, col=col)
            if v in _RESERVED and v not in ("proc", "func"):
                self.error("unexpected keyword in statement")
        e = self.parse_expr()
        nt = self.tok
        if nt.kind == "op":
            if nt.value in _ASSIGN_OPS:
                self.advance()
                val = self.parse_expr()
                return AssignStmt(target=e, op=nt.value, value=val, line=line, col=col)
            if nt.value == "@:=":
                return self._parse_at_assign(e, line, col)
        return self._expr_to_stmt(e)

    def _expr_to_stmt(self, e):
        if isinstance(e, Name) and e.name == "noop":
            return NoopStmt(line=e.line, col=e.col)
        return ExprStmt(expr=e, line=e.line, col=e.col)

    def parse_for(self):
        t = self.advance()
        line, col = t.line, t.col
        # `for N do ... end for` repeats the body N times (no loop variable).
        if self.tok.kind != "id" or (self.peek().kind == "id" and self.peek().value == "do"):
            if self.tok.kind == "id":
                nt = self.advance()
                count = Name(name=nt.value, line=nt.line, col=nt.col)
            else:
                count = self.parse_expr()
            self.expect_id("do")
            body = self.parse_stmts()
            self._end("for")
            one = Literal(value=1, kind="int", line=line, col=col)
            return ForStmt(body=body, var=None, key_var=None, container=False,
                           start=one, end=count, direction="to", line=line, col=col)
        var = key_var = None
        if self.at_id("key"):
            self.advance()
            key_var = self.ident("loop key variable").value
        else:
            if self.at_id("var"):  # tolerate `for var integer: i range`
                self.advance()
                self.parse_type()
                self.expect_op(":")
            var = self.ident("loop variable").value
            if self.at_op("."):
                self.advance()
                var = var + "." + self.ident("loop variable field").value
            if self.at_id("key"):
                self.advance()
                key_var = self.ident("loop key variable").value
        self.expect_id("range")
        first = self.parse_expr()
        node = ForStmt(body=[], var=var, key_var=key_var, line=line, col=col)
        if self.at_id("to", "downto") and key_var is None:
            node.direction = self.advance().value
            node.start = first
            node.end = self.parse_expr()
        else:
            node.container = True
            node.expr = first
        while self.at_id("step", "until"):
            kw = self.advance().value
            val = self.parse_expr()
            if kw == "step":
                if node.container:
                    self.error("'step' is only valid in numeric for loops")
                node.step = val
            else:
                node.until = val
        self.expect_id("do")
        node.body = self.parse_stmts()
        self._end("for")
        return node

    def parse_case(self):
        t = self.advance()
        subject = self.parse_expr()
        self.expect_id("of")
        whens = []
        otherwise = None
        while True:
            if self.at_id("when"):
                wt = self.advance()
                val = self.parse_expr()
                if self.at_op(","):
                    elems = [val]
                    while self.at_op(","):
                        self.advance()
                        elems.append(self.parse_expr())
                    val = SetLit(elements=elems, line=wt.line, col=wt.col)
                self.expect_op(":")
                whens.append((val, self.parse_stmts()))
            elif self.at_id("otherwise"):
                self.advance()
                self.expect_op(":")
                otherwise = self.parse_stmts()
            else:
                break
        self._end("case")
        return CaseStmt(expr=subject, whens=whens, otherwise=otherwise, line=t.line, col=t.col)

    def parse_block(self):
        t = self.advance()
        body = self.parse_stmts()
        catches = []
        otherwise = None
        if self.at_id("exception"):
            self.advance()
            while True:
                if self.at_id("catch"):
                    self.advance()
                    names = [self.ident("exception name").value]
                    while self.at_op(","):
                        self.advance()
                        names.append(self.ident("exception name").value)
                    self.expect_op(":")
                    stmts = self.parse_stmts()
                    for n in names:
                        catches.append((n, stmts))
                elif self.at_id("otherwise"):
                    self.advance()
                    self.expect_op(":")
                    otherwise = self.parse_stmts()
                else:
                    break
        self._end("block")
        return BlockStmt(body=body, catches=catches, otherwise=otherwise, line=t.line, col=t.col)

    # ---- expressions
    def _parse_at_assign(self, e, line, col):
        """Parse `@:= [idx]... value` (one or more index groups)."""
        self.advance()  # @:=
        indexes = []
        while self.at_op("[") and not (
                self.peek().kind == "op" and self.peek().value == "]"):
            self.advance()
            indexes.append(self.parse_expr())
            self.expect_op("]")
        val = self.parse_expr()
        stmt = AtAssignStmt(target=e, index=indexes[0], value=val,
                            line=line, col=col)
        stmt.extra_indexes = indexes[1:]
        return stmt

    def parse_expr_assign(self):
        """Expression optionally followed by an assignment operator (Seed7 allows
        assignments inside parentheses/call arguments, e.g. succeeds(x := f()))."""
        e = self.parse_expr()
        if self.tok.kind == "op" and self.tok.value == "@:=":
            return self._parse_at_assign(e, e.line, e.col)
        if self.tok.kind == "op" and self.tok.value in _ASSIGN_OPS:
            op = self.advance()
            val = self.parse_expr()
            return Binary(op=op.value, left=e, right=val, line=e.line, col=e.col)
        return e

    def parse_expr(self):
        return self.parse_binary(18)

    def _binop_info(self):
        """Return (op, level, assoc, ntokens) for the current token, or None."""
        t = self.tok
        if t.kind == "op":
            if t.value in _SYM_BIN:
                lv, a = _SYM_BIN[t.value]
                return t.value, lv, a, 1
            if t.value == "?":
                return "?", 16, "R", 1
            return None
        if t.kind == "id":
            v = t.value
            if v == "not":
                n = self.peek()
                if n.kind == "id" and n.value == "in":
                    return "not in", 12, "N", 2
                return None
            info = _WORD_BIN.get(v)
            if info:
                return v, info[0], info[1], 1
        return None

    def parse_binary(self, maxlevel: int):
        left = self.parse_unary()
        while True:
            info = self._binop_info()
            if info is None:
                break
            op, level, assoc, ntok = info
            if level > maxlevel:
                break
            for _ in range(ntok):
                self.advance()
            if op == "?":
                then_e = self.parse_binary(100)
                self.expect_op(":")
                else_e = self.parse_binary(16)
                left = Ternary(cond=left, then_expr=then_e, else_expr=else_e,
                               line=left.line, col=left.col)
                continue
            right = self.parse_binary(level if assoc == "R" else level - 1)
            left = Binary(op=op, left=left, right=right, line=left.line, col=left.col)
        return left

    def parse_unary(self):
        t = self.tok
        if t.kind == "op" and t.value in ("-", "+", "~", "!"):
            self.advance()
            # A trailing '_' marks an explicit bigInteger literal; the
            # i64::MIN special case only applies to plain integer literals.
            nxt_text = self.tok.text if self.tok.kind == "bigint" else ""
            operand = self.parse_binary(5)
            if (t.value == "-" and isinstance(operand, Literal) and operand.kind == "bigint"
                    and operand.value == 1 << 63 and not nxt_text.endswith("_")):
                return Literal(value=_BIGNUM_MIN, kind="int", line=t.line, col=t.col)
            return Unary(op=t.value, expr=operand, line=t.line, col=t.col)
        if t.kind == "id":
            if t.value == "conj":
                self.advance()
                return Unary(op="conj", expr=self.parse_binary(5), line=t.line, col=t.col)
            if t.value == "symb":
                # Prefix operator: `symb expr` converts to a symbol parameter.
                self.advance()
                operand = self.parse_binary(5)
                return Call(name="symb", args=[operand], line=t.line, col=t.col)
            if t.value == "not":
                self.advance()
                return Unary(op="not", expr=self.parse_binary(13), line=t.line, col=t.col)
        return self.parse_postfix(self.parse_primary())

    def _at_type_arg_start(self) -> bool:
        # Composite type used as a call argument, e.g. fromJson(s, array string).
        t = self.tok
        if t.kind != "id":
            return False
        p = self.peek()
        if t.value == "array":
            return p.kind == "id" or (p.kind == "op" and p.value == "[")
        if t.value == "hash":
            return p.kind == "op" and p.value == "["
        if t.value == "set":
            return p.kind == "id" and p.value == "of"
        return False

    def parse_postfix(self, e):
        while True:
            t = self.tok
            if t.kind != "op":
                return e
            v = t.value
            if v == ".":
                self.advance()
                nm = self.ident("field name")
                e = Field(base=e, name=nm.value, line=e.line, col=e.col)
            elif v == "[":
                # Typed array generator: TypeName [.. stop] times val /
                # TypeName [len n] times val (falls back to a slice).
                if isinstance(e, Name) and (
                        (self.peek().kind == "op" and self.peek().value == "..")
                        or (self.peek().kind == "id" and self.peek().value == "len")):
                    base_name = e.name
                    line0, col0 = e.line, e.col
                    self.advance()  # [
                    if self.at_id("len"):
                        self.advance()
                        length = self.parse_expr()
                        self.expect_op("]")
                        if self.at_id("times"):
                            self.advance()
                            val = self.parse_binary(8)
                            e = ArrayGen(start=None, length=length, value=val, mode="len",
                                         type_name=base_name, line=line0, col=col0)
                        else:
                            e = Slice(base=e, kind="len", start=None, end=None, length=length,
                                      line=line0, col=col0)
                    elif self.at_op(".."):
                        self.advance()
                        stop = None
                        if not self.at_op("]"):
                            stop = self.parse_expr()
                        self.expect_op("]")
                        if self.at_id("times"):
                            self.advance()
                            val = self.parse_binary(8)
                            e = ArrayGen(start=None, stop=stop, value=val, mode="range",
                                         type_name=base_name, line=line0, col=col0)
                        else:
                            e = Slice(base=e, kind="..", start=None, end=stop,
                                      line=line0, col=col0)
                    else:
                        e = self.parse_index(e)
                # Typed array literal: TypeName [] (elems)
                elif (isinstance(e, Name) and self.peek().kind == "op" and self.peek().value == "]"
                        and self.peek(2).kind == "op" and self.peek(2).value == "("):
                    self.advance()
                    self.advance()
                    elems = self._paren_elems()
                    e = ArrayLit(elements=elems, start=None, type_name=e.name,
                                 line=e.line, col=e.col)
                else:
                    e = self.parse_index(e)
            elif v == "!":
                # Both postfix factorial (`n!`) and infix binomial (`n ! k`) exist.
                nxt = self.peek()
                starts_expr = (nxt.kind in ("int", "float", "str", "char", "id")
                               or (nxt.kind == "op" and nxt.value in ("(", "-", "+", "~", "!")))
                if starts_expr:
                    return e  # leave `!` for parse_binary (binomial coefficient)
                self.advance()
                e = Unary(op="!", expr=e, line=e.line, col=e.col)
            elif v == "(":
                if not isinstance(e, Name):
                    self.error("call of non-name expression is not supported")
                if e.name == "hashset":
                    self.advance()
                    targs = []
                    if not self.at_op(")"):
                        while True:
                            targs.append(self.parse_type())
                            if self.at_op(","):
                                self.advance()
                                continue
                            break
                    self.expect_op(")")
                    e = Name(name=f"hashset({', '.join(a.raw for a in targs)})",
                             line=e.line, col=e.col)
                    continue
                self.advance()
                args = []
                if not self.at_op(")"):
                    while True:
                        if self._at_type_arg_start():
                            lt = self.tok
                            tr = self.parse_type()
                            args.append(Name(name=_type_text(tr), line=lt.line, col=lt.col))
                        else:
                            args.append(self.parse_expr_assign())
                        if self.at_op(","):
                            self.advance()
                            continue
                        break
                self.expect_op(")")
                e = Call(name=e.name, args=args, line=e.line, col=e.col)
            else:
                return e

    def parse_index(self, base):
        self.expect_op("[")
        line, col = base.line, base.col
        if self.at_op(".."):
            self.advance()
            end = None
            if not self.at_op("]"):
                end = self.parse_expr()
            self.expect_op("]")
            return Slice(base=base, kind="..", start=None, end=end, line=line, col=col)
        first = self.parse_expr()
        if self.at_id("default"):
            dt = self.advance()
            fallback = self.parse_expr()
            self.expect_op("]")
            idx = Binary(op="default", left=first, right=fallback, line=dt.line, col=dt.col)
            return Index(base=base, index=idx, line=line, col=col)
        if self.at_op(".."):
            self.advance()
            end = None
            if not self.at_op("]"):
                end = self.parse_expr()
            self.expect_op("]")
            return Slice(base=base, kind="..", start=first, end=end, line=line, col=col)
        if self.at_id("len", "fixLen"):
            kind = self.advance().value
            n = self.parse_expr()
            self.expect_op("]")
            return Slice(base=base, kind=kind, start=first, end=None, length=n, line=line, col=col)
        self.expect_op("]")
        return Index(base=base, index=first, line=line, col=col)

    def parse_primary(self):
        t = self.tok
        k = t.kind
        line, col = t.line, t.col
        if k == "int" or k == "bigint" or k == "float":
            self.advance()
            return Literal(value=t.value, kind=k, line=line, col=col)
        if k == "char":
            self.advance()
            return Literal(value=t.value, kind="char", line=line, col=col)
        if k == "str":
            self.advance()
            return Literal(value=t.value, kind="string", line=line, col=col)
        if k == "id":
            v = t.value
            if v == "TRUE" or v == "FALSE":
                self.advance()
                return Literal(value=(v == "TRUE"), kind="bool", line=line, col=col)
            if v == "NULL":
                self.advance()
                return Literal(value=None, kind="null", line=line, col=col)
            # Seed7-compiler dialect: action "ACE_CMP" literal.
            if v == "action" and self.peek().kind == "str":
                self.advance()
                t2 = self.tok
                self.advance()
                return Literal(value=t2.value, kind="action", line=line, col=col)
            if v in _RESERVED:
                self.error("expected expression")
            self.advance()
            return Name(name=v, line=line, col=col)
        if k == "op":
            v = t.value
            if v == "(":
                if (self.peek().kind == "id"
                        and self.peek().value in ("array", "hash", "set", "subrange", "subtype")):
                    self.advance()
                    ty = self.parse_type()
                    self.expect_op(")")
                    return Name(name=ty.raw, line=line, col=col)
                self.advance()
                e = self.parse_expr_assign()
                if self.at_op(","):
                    elems = [e]
                    while self.at_op(","):
                        self.advance()
                        if self.at_op(")"):
                            break
                        elems.append(self.parse_expr_assign())
                    self.expect_op(")")
                    return GroupExpr(elements=elems, line=line, col=col)
                self.expect_op(")")
                return e
            if v == "[":
                return self.parse_bracket()
            if v == "{":
                self.advance()
                elems = []
                if not self.at_op("}"):
                    while True:
                        a = self.parse_expr()
                        if self.at_op(".."):
                            self.advance()
                            b = self.parse_expr()
                            a = RangeExpr(start=a, end=b, line=a.line, col=a.col)
                        elems.append(a)
                        if self.at_op(","):
                            self.advance()
                            continue
                        break
                self.expect_op("}")
                return SetLit(elements=elems, line=line, col=col)
        self.error("expected expression")

    def parse_bracket(self):
        t = self.advance()  # [
        line, col = t.line, t.col
        if self.at_op("]"):
            self.advance()
            return ArrayLit(elements=self._paren_elems(), start=None, line=line, col=col)
        first = self.parse_expr()
        if self.at_op(":"):
            self.advance()
            value = self.parse_expr()
            self.expect_op("]")
            return HashEntry(key=first, value=value, line=line, col=col)
        if self.at_id("default"):
            dt = self.advance()
            fallback = self.parse_expr()
            self.expect_op("]")
            idx = Binary(op="default", left=first, right=fallback, line=dt.line, col=dt.col)
            return Index(base=base, index=idx, line=line, col=col)
        if self.at_op(".."):
            self.advance()
            stop = self.parse_expr()
            self.expect_op("]")
            self.expect_id("times")
            val = self.parse_binary(8)
            return ArrayGen(start=first, stop=stop, value=val, mode="range", line=line, col=col)
        if self.at_id("len"):
            self.advance()
            n = self.parse_expr()
            self.expect_op("]")
            self.expect_id("times")
            val = self.parse_binary(8)
            return ArrayGen(start=first, length=n, value=val, mode="len", line=line, col=col)
        self.expect_op("]")
        return ArrayLit(elements=self._paren_elems(), start=first, line=line, col=col)

    def _paren_elems(self) -> list:
        self.expect_op("(")
        elems = []
        if not self.at_op(")"):
            while True:
                elems.append(self.parse_expr())
                if self.at_op(","):
                    self.advance()
                    continue
                break
        self.expect_op(")")
        return elems


# ---------------------------------------------------------------- entry points

def parse_source(source: str, *, path: str = "<string>",
                 include_dirs: list | None = None,
                 resolve_includes: bool = False,
                 stdlib_files: set | None = None) -> Program:
    stdlib = set(stdlib_files) if stdlib_files is not None else _default_stdlib()
    prog = Program(source_path=path)
    ctx = _Context(include_dirs, resolve_includes, stdlib, prog)
    if resolve_includes and os.path.isfile(path):
        ctx.seen.add(os.path.realpath(path))
    if source.startswith("﻿"):
        source = source[1:]
    parser = Parser(tokenize(source, path), path, ctx)
    parser.parse_items(prog.items, top_level=True)
    return prog


def parse_file(path, *, include_dirs: list | None = None,
               stdlib_files: set | None = None) -> Program:
    p = os.fspath(path)
    with open(p, encoding="utf-8-sig") as fh:
        text = fh.read()
    return parse_source(text, path=p, include_dirs=include_dirs, resolve_includes=True,
                        stdlib_files=stdlib_files)
