"""Seed7 AST -> Rust source code generator.

The generator is duck-typed over AST nodes (class name + attributes, as
documented in docs/AST_SPEC.md); it never imports the frontend package.
"""

from __future__ import annotations

import dataclasses
import math
import sys
import zlib
from typing import Any, Optional

from . import names
from .tytable import (
    BUILTIN_TYPES, INTEGER, FLOAT, BOOLEAN, CHAR, STRING, TypeTable, Ty,
)
from .builtins_info import RET_TYPES


PRELUDE = r'''#![allow(dead_code, unused_variables, unused_mut, unused_parens, non_snake_case, unused_imports, unreachable_code, clippy::all)]
use rs7_runtime::*;

enum Rs7Control {
    Normal,
    Return(Value),
}

fn rs7_const_or_nullary(vm: &mut Vm, name: &str) -> RtResult<Value> {
    match const_value(name) {
        Ok(v) => Ok(v),
        Err(err) => {
            let unknown = match &err {
                Signal::Exn(e) => e.starts_with("UNKNOWN_CONSTANT"),
                _ => false,
            };
            if !unknown {
                return Err(err);
            }
            match call_builtin(vm, name, Vec::new()) {
                Ok(v) => Ok(v),
                Err(Signal::Exn(e)) if e.starts_with("UNKNOWN_BUILTIN") => {
                    Err(Signal::exn(&format!("UNKNOWN_CONSTANT:{}", name)))
                }
                Err(e) => Err(e),
            }
        }
    }
}

fn rs7_matches(v: &Value, ty: &str) -> bool {
    if ty == "type" {
        return true;
    }
    if matches_type(v, ty) {
        return true;
    }
    if !ty.contains(' ') {
        let s = format!("struct:{}", ty);
        if matches_type(v, &s) {
            return true;
        }
    }
    let kind = value_kind(v);
    if kind == ty {
        return true;
    }
    if let Some(rest) = kind.strip_prefix("struct:") {
        if rest == ty {
            return true;
        }
    }
    false
}

fn rs7_enum_is(v: &Value, ty: &str, ord: i64) -> bool {
    matches!(v, Value::Enum(t, o) if t == ty && *o == ord)
}
'''


def _cls(node: Any) -> str:
    return type(node).__name__


def _g(node: Any, attr: str, default: Any = None) -> Any:
    return getattr(node, attr, default)


def _indent(text: str, n: int) -> str:
    pad = " " * n
    out = []
    for line in text.split("\n"):
        if line.strip() == "":
            out.append("")
        else:
            out.append(pad + line)
    return "\n".join(out)


def _block(lines: list[str], indent: int = 4) -> str:
    if not lines:
        return "{}"
    body = "\n".join(_indent(l, indent) for l in lines)
    return "{\n" + body + "\n}"


class CodegenError(Exception):
    def __init__(self, message: str, *, path: str = "", line: int = 0, column: int = 0):
        super().__init__(message)
        self.message = message
        self.path = path
        self.line = line
        self.column = column
        self.col = column

    def __str__(self) -> str:
        if self.path and self.line:
            if self.column:
                return f"{self.path}:{self.line}:{self.column}: error: {self.message}"
            return f"{self.path}:{self.line}: error: {self.message}"
        if self.line:
            return f"line {self.line}: error: {self.message}"
        return f"error: {self.message}"


class VarInfo:
    __slots__ = ("name", "cell", "ty", "mode", "const")

    def __init__(self, name: str, cell: str, ty: Ty, mode: str = "local", const: bool = False):
        self.name = name
        self.cell = cell
        self.ty = ty
        self.mode = mode
        self.const = const


class FuncInfo:
    __slots__ = ("decl", "name", "is_proc", "is_operator", "operator", "index", "params",
                 "ret_type", "first_pos", "captures")

    def __init__(self, decl: Any, index: int, first_pos: int):
        self.decl = decl
        self.name = _g(decl, "name", "")
        self.is_proc = bool(_g(decl, "is_proc", False))
        self.is_operator = bool(_g(decl, "is_operator", False))
        self.operator = _g(decl, "operator", None)
        self.index = index
        self.params = list(_g(decl, "params", []) or [])
        self.ret_type = _g(decl, "ret_type", None)
        self.first_pos = first_pos
        self.captures = []


class GlobalInfo:
    __slots__ = ("decl", "name", "ty", "field", "init_code")

    def __init__(self, decl: Any, name: str, ty: Ty, field: str, init_code: Optional[str] = None):
        self.decl = decl
        self.name = name
        self.ty = ty
        self.field = field
        self.init_code = init_code


def _norm_type_key(tr: Any) -> str:
    if tr is None:
        return ""
    kind = _g(tr, "kind", "named")
    # Composite kinds are computed structurally first: template
    # instantiation substitutes children but leaves `raw` stale.
    if kind in ("array", "hash", "set"):
        if kind == "array":
            return "array " + _norm_type_key(_g(tr, "elem"))
        if kind == "hash":
            return "hash [%s] %s" % (_norm_type_key(_g(tr, "key")), _norm_type_key(_g(tr, "elem")))
        return "set of " + _norm_type_key(_g(tr, "elem"))
    raw = _g(tr, "raw", "") or ""
    if raw:
        return " ".join(str(raw).split())
    if kind == "array":
        return "array " + _norm_type_key(_g(tr, "elem"))
    if kind == "hash":
        return "hash [%s] %s" % (_norm_type_key(_g(tr, "key")), _norm_type_key(_g(tr, "elem")))
    if kind == "set":
        return "set of " + _norm_type_key(_g(tr, "elem"))
    if kind == "subrange":
        return "integer"
    if kind == "named":
        return str(_g(tr, "name", "") or "")
    return str(raw or kind)

_EXTRA_TYPE_NAMES = frozenset({
    "jsonValue", "jsonValueMap", "jsonValueArray", "jsonCategory",
    "jsonNull", "jsonBoolean", "jsonNumber", "jsonString", "jsonArray",
    "jsonObject", "jsonBase", "structElement", "structElementArray",
    "null_file", "time", "duration",
})

_SAFE_BUILTIN_RET = {
    "length": "integer", "ord": "integer", "chr": "char", "char": "char",
    "str": "string", "string": "string", "bstring": "bstring",
    "integer": "integer", "bigInteger": "bigInteger",
    "rational": "rational", "bigRational": "bigRational",
    "float": "float", "flt": "float",
    "complex": "complex", "bin64": "bin64", "bin32": "bin32", "bin16": "bin16",
    "compare": "integer", "pos": "integer", "rpos": "integer",
    "minIdx": "integer", "maxIdx": "integer", "card": "integer",
    "bitLength": "integer", "numerator": "integer", "denominator": "integer",
    "odd": "boolean", "isDigit": "boolean", "isLetter": "boolean",
    "isUpper": "boolean", "isLower": "boolean", "isWhiteSpace": "boolean",
    "startsWith": "boolean", "endsWith": "boolean", "isNaN": "boolean",
    "isInfinity": "boolean", "eof": "boolean", "contains": "boolean",
    "sqrt": "float", "sin": "float", "cos": "float", "tan": "float",
    "asin": "float", "acos": "float", "atan": "float", "atan2": "float",
    "exp": "float", "ln": "float", "log": "float", "log10": "float",
    "log2": "float", "sinh": "float", "cosh": "float", "tanh": "float",
    "abs": "arg0", "gcd": "arg0", "succ": "arg0", "pred": "arg0",
    "min": "arg0", "max": "arg0", "sqr": "arg0",
}
_STR_OR_CHAR_BUILTINS = frozenset({
    "upper", "lower", "trim", "ltrim", "rtrim", "reverse", "replace",
    "literal", "substr",
})


class Codegen:
    def __init__(self, program: Any, source_name: str = "program", strict: bool = True):
        self.program = program
        self.source_name = source_name or "program"
        self.strict = bool(strict)
        self.path = _g(program, "source_path", "") or self.source_name
        self.types = TypeTable()
        self.globals: list[GlobalInfo] = []
        self.global_by_name: dict[str, GlobalInfo] = {}
        self.top_stmts: list[Any] = []
        self.funcs: list[FuncInfo] = []
        self.funcs_by_name: dict[str, list[FuncInfo]] = {}
        self.operators: dict[str, list[FuncInfo]] = {}
        self.main_func: Optional[FuncInfo] = None
        self.struct_order: list[str] = []
        self.scopes: list[dict[str, VarInfo]] = [{}]
        self.func_kind = "init"
        self.ret_ty: Ty = Ty("unknown", "?")
        self.result_cell: Optional[str] = None
        self.closure_depth = 0
        self._field_cache: dict[str, dict[str, Ty]] = {}
        self._collect()

    # ------------------------------------------------------------ errors
    def fail(self, node: Any, message: str):
        line = int(_g(node, "line", 0) or 0)
        col = int(_g(node, "col", _g(node, "column", 0)) or 0)
        raise CodegenError(message, path=self.path, line=line, column=col)

    # ------------------------------------------------------------ closures
    def _compute_captures(self, kept) -> None:
        # For nested functions, find free variables that resolve to
        # enclosing-function locals/params and turn them into synthetic
        # inout parameters (renaming Name nodes in the nested decl).
        def collect_names(node, acc):
            if node is None or isinstance(node, (str, int, float, bool)):
                return
            if _cls(node) == "Name":
                acc.add(_g(node, "name", ""))
                return
            if isinstance(node, (list, tuple)):
                for x in node:
                    collect_names(x, acc)
                return
            if dataclasses.is_dataclass(node) and not isinstance(node, type):
                for f in dataclasses.fields(node):
                    collect_names(getattr(node, f.name), acc)

        def rename_names(node, mapping, is_root=True):
            if node is None or isinstance(node, (str, int, float, bool)):
                return
            if _cls(node) == "Name":
                nm = _g(node, "name", "")
                if nm in mapping:
                    node.name = mapping[nm]
                return
            if isinstance(node, list):
                for x in node:
                    rename_names(x, mapping, False)
                return
            if isinstance(node, tuple):
                for x in node:
                    rename_names(x, mapping, False)
                return
            if dataclasses.is_dataclass(node) and not isinstance(node, type):
                sub_mapping = mapping
                if not is_root and _cls(node) == "FuncDecl":
                    # Names declared by this nested function shadow the
                    # enclosing scope: do not rename them here.
                    shadow = set()
                    for prm in _g(node, "params", []) or []:
                        if _g(prm, "name", ""):
                            shadow.add(_g(prm, "name", ""))
                    for loc in _g(node, "locals", []) or []:
                        if _g(loc, "name", ""):
                            shadow.add(_g(loc, "name", ""))
                    rn = _g(node, "result_name", None)
                    if rn:
                        shadow.add(rn)
                    sub_mapping = {k: v for k, v in mapping.items() if k not in shadow}
                for f in dataclasses.fields(node):
                    rename_names(getattr(node, f.name), sub_mapping, False)

        def parent_vars(decl):
            out = []
            for prm in _g(decl, "params", []) or []:
                nm = _g(prm, "name", "")
                if nm:
                    out.append((nm, _g(prm, "type")))
            rn = _g(decl, "result_name", None)
            if rn and rn != "__result":
                out.append((rn, _g(decl, "result_type") or _g(decl, "ret_type")))
            for loc in _g(decl, "locals", []) or []:
                nm = _g(loc, "name", "")
                if nm:
                    out.append((nm, _g(loc, "type")))
            for (synth, _orig, tref) in self._captures.get(id(decl), []):
                out.append((synth, tref))
            return out

        # Process in _collect order: parents precede their nested decls in
        # `kept` only if they appear earlier in items; use parent map chain.
        pending = [fi for fi in kept if id(fi.decl) in self._nested_parent]
        # Stable topological order: repeatedly process those whose parent
        # captures are already computed (or parent is not nested).
        progress = True
        guard = 0
        done = set()
        while pending and guard < 1000:
            guard += 1
            nxt = []
            moved = False
            for fi in pending:
                parent = self._nested_parent.get(id(fi.decl))
                if parent is None or id(parent) not in self._nested_parent or id(parent) in done:
                    decl = fi.decl
                    own = set()
                    for prm in _g(decl, "params", []) or []:
                        if _g(prm, "name", ""):
                            own.add(_g(prm, "name", ""))
                    for loc in _g(decl, "locals", []) or []:
                        if _g(loc, "name", ""):
                            own.add(_g(loc, "name", ""))
                    rn = _g(decl, "result_name", None)
                    if rn:
                        own.add(rn)
                    nested_names = set()
                    for nd in _g(decl, "nested", []) or []:
                        if _g(nd, "name", ""):
                            nested_names.add(_g(nd, "name", ""))
                    used = set()
                    collect_names(decl, used)
                    caps = []
                    if parent is not None:
                        for (vname, vtref) in parent_vars(parent):
                            if vname in used and vname not in own and vname not in nested_names:
                                caps.append(("__cap_" + vname, vname, vtref))
                    self._captures[id(decl)] = caps
                    fi.captures = caps
                    if caps:
                        rename_names(decl, {orig: synth for (synth, orig, _t) in caps})
                    done.add(id(decl))
                    moved = True
                else:
                    nxt.append(fi)
            pending = nxt
            if not moved:
                break

    def _capture_arg_code(self, orig: str, synth: str) -> str:
        vi = self.lookup(orig)
        if vi is not None:
            return f"{vi.cell}.clone()"
        vi = self.lookup(synth)
        if vi is not None:
            return f"{vi.cell}.clone()"
        suffix = "__cap_" + orig
        for sc in reversed(self.scopes):
            for nm, info in sc.items():
                if nm == suffix or nm.endswith(suffix):
                    return f"{info.cell}.clone()"
        return "cell_empty()"

    # ------------------------------------------------------------ collection
    def _collect(self) -> None:
        items = list(_g(self.program, "items", []) or [])
        # Hoist nested declarations (from nested funcs and template
        # instantiations) to the top-level item pool.
        self._nested_parent = {}
        self._captures = {}

        def _expand(pool, parent=None):
            out = []
            for it in pool:
                out.append(it)
                if parent is not None:
                    self._nested_parent[id(it)] = parent
                for nd in _g(it, "nested", []) or []:
                    out.extend(_expand([nd], it))
            return out

        items = _expand(items)
        # 0. top-level statements (initialization assignments, macro calls)
        for item in items:
            if _cls(item).endswith("Stmt"):
                self.top_stmts.append(item)
        # 1. types first (aliases may be used before their declaration)
        for item in items:
            if _cls(item) == "TypeDecl":
                name = _g(item, "name", "")
                if not name:
                    continue
                self.types.add_decl(item)
                if name not in self.struct_order and name in self.types.structs:
                    self.struct_order.append(name)
        # 2. merge functions (forwards with definitions), globals
        merged: dict[tuple, FuncInfo] = {}
        merged_order: list[FuncInfo] = []
        counter = 0
        for item in items:
            cls = _cls(item)
            if cls == "VarDecl":
                if _g(item, "is_forward", False):
                    counter += 1
                    continue
                name = _g(item, "name", "")
                ty = self.resolve_tr(_g(item, "type"))
                field = "g_" + names.enc(name)
                if name in self.global_by_name:
                    gi = self.global_by_name[name]
                    gi.decl = item
                    gi.ty = ty
                else:
                    gi = GlobalInfo(item, name, ty, field)
                    self.globals.append(gi)
                    self.global_by_name[name] = gi
            elif cls == "FuncDecl":
                name = _g(item, "name", "")
                is_op = (bool(_g(item, "is_operator", False))
                         or bool(_g(item, "operator", None))
                         or str(name).startswith("operator:"))
                op = _g(item, "operator", None)
                if is_op and not op:
                    op = str(name).split(":", 1)[1] if ":" in str(name) else str(name)
                params = list(_g(item, "params", []) or [])
                sig = ("op" if is_op else "fn", op if is_op else name, len(params),
                       tuple(_norm_type_key(_g(p, "type")) for p in params))
                if sig in merged:
                    fi = merged[sig]
                    prev_forward = bool(_g(fi.decl, "forward", False))
                    new_forward = bool(_g(item, "forward", False))
                    if not new_forward:
                        fi.decl = item
                        fi.is_proc = bool(_g(item, "is_proc", False))
                        fi.params = params
                        fi.ret_type = _g(item, "ret_type", None)
                else:
                    fi = FuncInfo(item, -1, counter)
                    merged[sig] = fi
                    merged_order.append(fi)
            counter += 1
        # 3. drop pure forwards, assign deterministic indexes
        kept = [fi for fi in merged_order if not _g(fi.decl, "forward", False)]
        for idx, fi in enumerate(kept):
            fi.index = idx
        self._compute_captures(kept)
        for fi in kept:
            self.funcs.append(fi)
            if fi.is_operator:
                op = fi.operator or fi.name
                if op.startswith("operator:"):
                    op = op.split(":", 1)[1]
                self.operators.setdefault(op, []).append(fi)
            else:
                self.funcs_by_name.setdefault(fi.name, []).append(fi)
        # 3b. implicit standard-stream globals (stdio.s7i / console.s7i / keybd.s7i)
        # These are ordinary mutable Seed7 file variables (IN, OUT, KEYBOARD, STD_CONSOLE).
        for std_name, std_init in (("IN", "STD_IN"), ("OUT", "STD_OUT"),
                                   ("KEYBOARD", "KEYBOARD"), ("STD_CONSOLE", "STD_OUT"),
                                   ("STD_IN", "STD_IN"), ("STD_OUT", "STD_OUT"),
                                   ("STD_ERR", "STD_ERR"), ("STD_NULL", "STD_NULL")):
            if std_name not in self.global_by_name:
                gi = GlobalInfo(None, std_name, Ty("named", "file"), "g_" + names.enc(std_name),
                                init_code=f"const_value({names.rs_str(std_init)})?")
                self.globals.append(gi)
                self.global_by_name[std_name] = gi
        if "osFiles" not in self.global_by_name:
            gi = GlobalInfo(None, "osFiles", Ty("named", "fileSys"), "g_" + names.enc("osFiles"),
                            init_code="v_void()")
            self.globals.append(gi)
            self.global_by_name["osFiles"] = gi
        # Skipped-library globals assigned by user programs (stdio.s7i /
        # draw.s7i): PROT_OUTFILE (file, init STD_OUT) and curr_win
        # (PRIMITIVE_WINDOW, init its default value).
        if "PROT_OUTFILE" not in self.global_by_name:
            gi = GlobalInfo(None, "PROT_OUTFILE", Ty("named", "file"),
                            "g_" + names.enc("PROT_OUTFILE"),
                            init_code=f"const_value({names.rs_str('STD_OUT')})?")
            self.globals.append(gi)
            self.global_by_name["PROT_OUTFILE"] = gi
        if "curr_win" not in self.global_by_name:
            gi = GlobalInfo(None, "curr_win", Ty("named", "PRIMITIVE_WINDOW"),
                            "g_" + names.enc("curr_win"),
                            init_code=f"make_struct({names.rs_str('PRIMITIVE_WINDOW')}, Vec::new())")
            self.globals.append(gi)
            self.global_by_name["curr_win"] = gi
        # 4. user main
        for fi in self.funcs_by_name.get("main", []):
            if len(fi.params) == 0:
                if self.main_func is None or (fi.is_proc and not self.main_func.is_proc):
                    self.main_func = fi

    # ------------------------------------------------------------ type helpers
    def resolve_tr(self, tr: Any) -> Ty:
        if tr is None:
            return Ty("unknown", "?")
        try:
            ty = self.types.resolve(tr)
        except Exception:
            ty = None
        return ty if ty is not None else Ty("unknown", "?")

    def resolve_type_string(self, s: str) -> Optional[Ty]:
        if not s:
            return None
        s = " ".join(str(s).strip().split())
        if s in self.types.decls or s in self.types.structs or s in BUILTIN_TYPES:
            return self.types.named(s)
        if s == "array" or s.startswith("array "):
            rest = s[5:].strip()
            idx: Ty = INTEGER
            if rest.startswith("["):
                j = rest.find("]")
                if j < 0:
                    return None
                idx_inner = rest[1:j].strip()
                if not idx_inner or ".." in idx_inner or idx_inner.lstrip("+-").isdigit():
                    idx = INTEGER
                else:
                    idx = self.resolve_type_string(idx_inner) or Ty("unknown", idx_inner)
                rest = rest[j + 1:].strip()
            if not rest:
                return Ty("array", elem=Ty("unknown", "?"), index=idx)
            elem = self.resolve_type_string(rest) or Ty("named", rest)
            return Ty("array", elem=elem, index=idx)
        if s == "hash" or s.startswith("hash "):
            rest = s[4:].strip()
            key: Ty = Ty("unknown", "?")
            if rest.startswith("["):
                j = rest.find("]")
                if j < 0:
                    return None
                key = self.resolve_type_string(rest[1:j]) or Ty("named", rest[1:j].strip())
                rest = rest[j + 1:].strip()
            val = (self.resolve_type_string(rest) or Ty("named", rest)) if rest else Ty("unknown", "?")
            return Ty("hash", key=key, elem=val)
        if s.startswith("set of ") or s == "set":
            rest = s[6:].strip() if s.startswith("set of") else ""
            elem = (self.resolve_type_string(rest) or Ty("unknown", "?")) if rest else Ty("unknown", "?")
            return Ty("set", elem=elem)
        if s.startswith("subrange") or s.startswith("subtype"):
            return INTEGER
        return None

    def is_type_name(self, name: str) -> bool:
        if not name:
            return False
        if name in self.types.decls or name in self.types.structs or name in BUILTIN_TYPES:
            return True
        if name in _EXTRA_TYPE_NAMES:
            return True
        for pfx in ("array", "hash", "set of", "subrange", "subtype"):
            if name.startswith(pfx):
                return self.resolve_type_string(name) is not None
        return False

    def _struct_field_ty(self, struct_name: str, field_name: str) -> Ty:
        cache = self._field_cache.get(struct_name)
        if cache is None:
            cache = {}
            for f in self.types.all_fields(struct_name):
                fn = _g(f, "name", "")
                cache[fn] = self.resolve_tr(_g(f, "type"))
            self._field_cache[struct_name] = cache
        return cache.get(field_name, Ty("unknown", "?"))

    def elem_hint(self, ty: Optional[Ty]) -> str:
        if ty is None:
            return ""
        if ty.kind == "unknown":
            return ""
        if ty.kind == "array":
            inner = self.elem_hint(ty.elem)
            return ("array " + inner) if inner else ""
        if ty.kind == "set":
            inner = self.elem_hint(ty.elem)
            return ("set of " + inner) if inner else "set"
        if ty.kind == "named" and ty.name == "unknown":
            return ""
        return ty.canon

    def _ty_from_literal(self, node: Any) -> Ty:
        kind = _g(node, "kind", "")
        if kind == "int":
            return INTEGER
        if kind == "bigint":
            return Ty("named", "bigInteger")
        if kind == "float":
            return FLOAT
        if kind == "bool":
            return BOOLEAN
        if kind == "char":
            return CHAR
        if kind == "string":
            return STRING
        if kind == "null":
            return Ty("named", "void")
        return Ty("unknown", "?")

    # ------------------------------------------------------------ scopes
    def reset_ctx(self, kind: str, ret_ty: Optional[Ty] = None) -> None:
        self.scopes = [{}]
        self.func_kind = kind
        self.ret_ty = ret_ty if ret_ty is not None else Ty("unknown", "?")
        self.result_cell = None
        self.closure_depth = 0
        self.in_chunk = False
        self.chunk_ret_cell = None
        self.chunk_retval_cell = None

    def push_scope(self) -> None:
        self.scopes.append({})

    def pop_scope(self) -> None:
        if len(self.scopes) > 1:
            self.scopes.pop()

    def add_var(self, info: VarInfo) -> None:
        self.scopes[-1][info.name] = info

    def lookup(self, name: str) -> Optional[VarInfo]:
        for sc in reversed(self.scopes):
            if name in sc:
                return sc[name]
        return None

    # ------------------------------------------------------------ defaults
    def default_expr_for_ty(self, ty: Ty) -> str:
        ty = ty or Ty("unknown", "?")
        if ty.kind == "struct":
            if ty.name in self.types.structs:
                return f"{names.default_fn_name(ty.name)}(vm, g)?"
            return f"default_value({names.rs_str(ty.name)})?"
        if ty.kind == "array":
            hint = self.elem_hint(ty.elem)
            return f"make_array(v_int(1), Vec::new(), {names.rs_str(hint)})?"
        if ty.kind == "hash":
            kh = self.elem_hint(ty.key)
            vh = self.elem_hint(ty.elem)
            return f"make_hash({names.rs_str(kh)}, {names.rs_str(vh)})"
        if ty.kind == "set":
            return "make_set_empty()"
        if ty.kind == "enum":
            return f"Value::Enum({names.rs_str(ty.name)}.to_string(), 0)"
        if ty.kind == "named":
            if ty.name == "void":
                return "v_void()"
            return f"default_value({names.rs_str(ty.name)})?"
        return f"default_value({names.rs_str(ty.canon)})?"

    def _const_int_expr(self, expr: Any, depth: int = 0) -> Optional[int]:
        if expr is None or depth > 8:
            return None
        cls = _cls(expr)
        if cls == "Literal":
            kind = _g(expr, "kind", "")
            if kind in ("int", "bigint"):
                try:
                    return int(_g(expr, "value"))
                except Exception:
                    return None
            return None
        if cls == "Unary" and _g(expr, "op", "") in ("+", "-"):
            v = self._const_int_expr(_g(expr, "expr"), depth + 1)
            if v is None:
                return None
            return -v if _g(expr, "op", "") == "-" else v
        return None

    @staticmethod
    def _const_int_text(text: str) -> Optional[int]:
        t = str(text).strip().replace("_", "")
        if not t:
            return None
        try:
            if t.lower().startswith("0x"):
                return int(t, 16)
            return int(t, 10)
        except Exception:
            return None

    def _array_default_expr(self, tr: Any) -> str:
        elem_tr = _g(tr, "elem")
        elem_ty = self.resolve_tr(elem_tr)
        hint = self.elem_hint(elem_ty)
        idx = _g(tr, "index")
        start_code = "v_int(1)"
        count: Optional[int] = None
        if idx is not None:
            ik = _g(idx, "kind", "unknown")
            if ik == "subrange":
                lo = self._const_int_expr(_g(idx, "low"))
                hi = self._const_int_expr(_g(idx, "high"))
                if lo is not None:
                    start_code = f"v_int({lo})"
                    if hi is not None:
                        count = max(0, hi - lo + 1)
            elif ik == "unknown":
                n = self._const_int_text(_g(idx, "raw", ""))
                if n is not None and n >= 0:
                    start_code = "v_int(1)"
                    count = n
            elif ik == "named":
                nm = _g(idx, "name", "")
                if nm == "char":
                    start_code = "v_char('\\0')"
        if count is not None:
            elem_default = self.default_expr_for_tr(elem_tr)
            elems = f"vec![{elem_default}; {count}]"
            return f"make_array({start_code}, {elems}, {names.rs_str(hint)})?"
        return f"make_array({start_code}, Vec::new(), {names.rs_str(hint)})?"

    def default_expr_for_tr(self, tr: Any, owner: Optional[str] = None,
                            seen: Optional[set] = None) -> str:
        if tr is None:
            return "v_void()"
        if seen is None:
            seen = set()
        kind = _g(tr, "kind", "named")
        if owner and owner in self.types.enums:
            return f"Value::Enum({names.rs_str(owner)}.to_string(), 0)"
        if kind == "named":
            name = _g(tr, "name", "") or _g(tr, "raw", "")
            if name and name in self.types.enums:
                return f"Value::Enum({names.rs_str(name)}.to_string(), 0)"
            if name and name in self.types.decls and name not in seen:
                seen = set(seen)
                seen.add(name)
                d = self.types.decls[name]
                return self.default_expr_for_tr(_g(d, "type"), owner=name, seen=seen)
            return self.default_expr_for_ty(self.resolve_tr(tr))
        if kind == "array":
            return self._array_default_expr(tr)
        if kind == "struct":
            if owner and owner in self.types.structs:
                return self.default_expr_for_ty(Ty("struct", owner))
            return self.default_expr_for_ty(self.resolve_tr(tr))
        if owner and owner in self.types.enums:
            return f"Value::Enum({names.rs_str(owner)}.to_string(), 0)"
        return self.default_expr_for_ty(self.resolve_tr(tr))

    def default_expr_for_type_name(self, name: str) -> Optional[str]:
        if name in self.types.decls:
            d = self.types.decls[name]
            return self.default_expr_for_tr(_g(d, "type"), owner=name, seen={name})
        if name in self.types.structs:
            return self.default_expr_for_ty(Ty("struct", name))
        if name in self.types.enums:
            return f"Value::Enum({names.rs_str(name)}.to_string(), 0)"
        ty = self.resolve_type_string(name)
        if ty is not None:
            return self.default_expr_for_ty(ty)
        return None

    # ------------------------------------------------------------ type inference
    def infer_type(self, expr: Any) -> Ty:
        if expr is None:
            return Ty("unknown", "?")
        try:
            return self._infer_type(expr)
        except Exception:
            return Ty("unknown", "?")

    def _infer_type(self, expr: Any) -> Ty:
        cls = _cls(expr)
        if cls == "Literal":
            return self._ty_from_literal(expr)
        if cls == "Name":
            name = _g(expr, "name", "")
            vi = self.lookup(name)
            if vi is not None:
                return vi.ty
            gi = self.global_by_name.get(name)
            if gi is not None:
                return gi.ty
            ev = self.types.enum_values.get(name)
            if ev is not None:
                return Ty("enum", ev[0])
            cands = [fi for fi in self.funcs_by_name.get(name, []) if len(fi.params) == 0 and not fi.is_proc]
            if len(cands) == 1:
                return self.resolve_tr(cands[0].ret_type)
            return Ty("unknown", "?")
        if cls == "Unary":
            op = _g(expr, "op", "")
            if op == "not":
                return BOOLEAN
            inner = self.infer_type(_g(expr, "expr"))
            if op == "!":
                if inner.kind == "named" and inner.name == "bigInteger":
                    return inner
                return INTEGER
            return inner
        if cls == "Binary":
            return self._infer_binary(expr)
        if cls == "Ternary":
            a = self.infer_type(_g(expr, "then_expr"))
            b = self.infer_type(_g(expr, "else_expr"))
            if a.kind != "unknown" and a.canon == b.canon:
                return a
            return Ty("unknown", "?")
        if cls == "Index":
            return self._index_result_ty(self.infer_type(_g(expr, "base")))
        if cls == "Slice":
            base_ty = self.infer_type(_g(expr, "base"))
            if base_ty.kind in ("array", "hash", "set", "unknown"):
                return base_ty
            if base_ty.kind == "named" and base_ty.name == "string":
                return STRING
            return Ty("unknown", "?")
        if cls == "Field":
            return self._infer_field(expr)
        if cls == "ArrayLit":
            elems = list(_g(expr, "elements", []) or [])
            flat = self._flatten_lit_elems(elems)
            if flat and _cls(flat[0]) == "HashEntry":
                return Ty("hash", key=self.infer_type(_g(flat[0], "key")),
                          elem=self.infer_type(_g(flat[0], "value")))
            elem_ty = self.infer_type(elems[0]) if elems else Ty("unknown", "?")
            start = _g(expr, "start")
            idx_ty = INTEGER
            if start is not None:
                st = self.infer_type(start)
                if st.kind == "named" and st.name == "char":
                    idx_ty = CHAR
            return Ty("array", elem=elem_ty, index=idx_ty)
        if cls == "ArrayGen":
            val = _g(expr, "value")
            elem_ty = self.infer_type(val) if val is not None else Ty("unknown", "?")
            start = _g(expr, "start")
            idx_ty = INTEGER
            if start is not None:
                st = self.infer_type(start)
                if st.kind == "named" and st.name == "char":
                    idx_ty = CHAR
            return Ty("array", elem=elem_ty, index=idx_ty)
        if cls == "SetLit":
            elems = list(_g(expr, "elements", []) or [])
            elem_ty = Ty("unknown", "?")
            for el in elems:
                if _cls(el) == "RangeExpr":
                    elem_ty = self.infer_type(_g(el, "start"))
                else:
                    elem_ty = self.infer_type(el)
                if elem_ty.kind != "unknown":
                    break
            return Ty("set", elem=elem_ty)
        if cls == "RangeExpr":
            return Ty("set", elem=self.infer_type(_g(expr, "start")))
        if cls == "Call":
            return self._infer_call(expr)
        return Ty("unknown", "?")

    def _index_result_ty(self, base_ty: Ty) -> Ty:
        if base_ty.kind == "array":
            return base_ty.elem or Ty("unknown", "?")
        if base_ty.kind == "hash":
            return base_ty.elem or Ty("unknown", "?")
        if base_ty.kind == "named" and base_ty.name == "string":
            return CHAR
        return Ty("unknown", "?")

    def _infer_binary(self, expr: Any) -> Ty:
        op = _g(expr, "op", "")
        if op == "default":
            return self.infer_type(_g(expr, "left"))
        if op in ("=", "<>", "<", ">", "<=", ">=", "in", "not in", "and", "or", "xor", "contains"):
            return BOOLEAN
        # User-defined operator overloads (e.g. color * float) take
        # precedence over the built-in numeric result rules.
        if op in ("+", "-", "*", "/", "<<", ">>", "div", "rem", "mdiv", "ceilDiv", "mod", "**"):
            lt0 = self.infer_type(_g(expr, "left"))
            rt0 = self.infer_type(_g(expr, "right"))
            for cand in self.operators.get(op, []):
                if len(cand.params) != 2:
                    continue
                p0 = self.resolve_tr(_g(cand.params[0], "type"))
                p1 = self.resolve_tr(_g(cand.params[1], "type"))
                if self.types.compat(lt0, p0) != "no" and self.types.compat(rt0, p1) != "no":
                    return self.resolve_tr(cand.ret_type)
        if op in ("<<", ">>", "div", "rem", "mdiv", "ceilDiv", "mod", "**"):
            return self.infer_type(_g(expr, "left"))
        if op == "times":
            return Ty("array", elem=self.infer_type(_g(expr, "right")), index=INTEGER)
        if op == "<&":
            return STRING
        if op == "&":
            lt = self.infer_type(_g(expr, "left"))
            rt = self.infer_type(_g(expr, "right"))
            if lt.kind == "named" and lt.name == "string" and (
                    (rt.kind == "named" and rt.name in ("string", "char"))):
                return STRING
            if rt.kind == "named" and rt.name == "string" and (
                    lt.kind == "named" and lt.name in ("string", "char")):
                return STRING
            if lt.kind == "array" and rt.kind == "array":
                if lt.elem is not None and rt.elem is not None and lt.elem.canon == rt.elem.canon:
                    return Ty("array", elem=lt.elem, index=INTEGER)
            if lt.kind == "array" and rt.kind != "unknown":
                # appending a single value still yields the same array type
                if lt.elem is not None and lt.elem.canon == rt.canon:
                    return Ty("array", elem=lt.elem, index=INTEGER)
            return Ty("unknown", "?")
        if op in ("+", "-", "*", "/"):
            lt = self.infer_type(_g(expr, "left"))
            rt = self.infer_type(_g(expr, "right"))
            if lt.kind == "unknown" or rt.kind == "unknown":
                return Ty("unknown", "?")
            if lt.kind != "named" or rt.kind != "named":
                return Ty("unknown", "?")
            kinds = (lt.name, rt.name)
            if op == "/":
                if "complex" in kinds:
                    return Ty("named", "complex")
                if "float" in kinds:
                    return Ty("named", "float")
                if kinds[0] == "integer" and kinds[1] == "integer":
                    return Ty("named", "rational")
                return Ty("unknown", "?")
            if "complex" in kinds:
                return Ty("named", "complex")
            if "float" in kinds:
                return Ty("named", "float")
            if "bigRational" in kinds:
                return Ty("named", "bigRational")
            if "rational" in kinds:
                return Ty("named", "rational")
            if "bigInteger" in kinds:
                return Ty("named", "bigInteger")
            if kinds[0] == "integer" and kinds[1] == "integer":
                return INTEGER
            return Ty("unknown", "?")
        if op in ("lpad", "rpad", "lpad0", "sci", "exp"):
            return STRING
        return Ty("unknown", "?")

    def _infer_field(self, expr: Any) -> Ty:
        base = _g(expr, "base")
        fname = _g(expr, "name", "")
        if _cls(base) == "Name":
            bname = _g(base, "name", "")
            if self.lookup(bname) is None and bname not in self.global_by_name:
                ty = self.resolve_type_string(bname)
                if ty is not None and fname in ("value", "first", "last"):
                    return ty
        base_ty = self.infer_type(base)
        if base_ty.kind == "struct":
            return self._struct_field_ty(base_ty.name, fname)
        if base_ty.kind == "named" and base_ty.name == "complex" and fname in ("re", "im"):
            return FLOAT
        return Ty("unknown", "?")

    def _infer_call(self, expr: Any) -> Ty:
        name = _g(expr, "name", "")
        args = list(_g(expr, "args", []) or [])
        fit = []
        for fi in self.funcs_by_name.get(name, []):
            if fi.is_proc or not self._arity_fits(fi, len(args)):
                continue
            ok = True
            for i, p in enumerate(fi.params[:len(args)]):
                c = self.types.compat(self.infer_type(args[i]), self.resolve_tr(_g(p, "type")))
                if c == "no":
                    ok = False
                    break
            if ok:
                fit.append(fi)
        if len(fit) == 1:
            all_yes = True
            fi = fit[0]
            for i, p in enumerate(fi.params[:len(args)]):
                c = self.types.compat(self.infer_type(args[i]), self.resolve_tr(_g(p, "type")))
                if c != "yes":
                    all_yes = False
                    break
            if all_yes:
                return self.resolve_tr(fi.ret_type)
            return Ty("unknown", "?")
        if len(fit) > 1:
            rts = [self.resolve_tr(f.ret_type) for f in fit]
            if all(r.canon == rts[0].canon for r in rts) and rts[0].kind != "unknown":
                return rts[0]
        safe = _SAFE_BUILTIN_RET.get(name)
        if safe is not None:
            if safe == "arg0":
                if not args:
                    return Ty("unknown", "?")
                at = self.infer_type(args[0])
                if at.kind == "unknown" or at.wildcard:
                    return Ty("unknown", "?")
                return at
            return Ty("named", safe)
        if name in _STR_OR_CHAR_BUILTINS:
            if args:
                at = self.infer_type(args[0])
                if at.kind == "named" and at.name == "char":
                    return CHAR
                if at.kind == "named" and at.name == "string":
                    return STRING
            return Ty("unknown", "?")
        return Ty("unknown", "?")

    # ------------------------------------------------------------ statements
    def compile_body(self, body: list[Any], ind: int) -> str:
        return "".join(self.compile_stmt(st, ind) for st in (body or []))

    def compile_stmt(self, st: Any, ind: int) -> str:
        cls = _cls(st)
        pad = " " * ind
        if cls == "NoopStmt":
            return pad + "// noop\n"
        if cls == "AssignStmt":
            target = _g(st, "target")
            op = _g(st, "op", ":=")
            if not self.is_assignable(target):
                if self.strict:
                    self.fail(st, f"assignment target is not an lvalue: {_cls(target)}")
                return pad + 'return Err(Signal::exn("UNSUPPORTED_LVALUE"));\n'
            val = self.compile_expr(_g(st, "value"))
            if op == ":=" and _cls(target) == "Field" and _g(target, "name", "") == "bufferChar":
                bty = self.infer_type(_g(target, "base"))
                if bty.canon == "file" or bty.kind == "unknown":
                    bcell = self.compile_cell(_g(target, "base"))
                    return f"{pad}set_buffer_char(&({bcell}), &({val}))?;\n"
            cell = self.compile_cell(target)
            if op in ("&:=", "|:="):
                tt = self.infer_type(target)
                if tt.kind == "named" and tt.name == "boolean":
                    cond = "as_bool(&read(&" + cell + "))?" if op == "&:=" else "!as_bool(&read(&" + cell + "))?"
                    return (f"{pad}if {cond} {{\n{pad}    let rs7_bv: Value = {val};\n"
                            f"{pad}    assign_op(&({cell}), \":=\", rs7_bv)?;\n{pad}}}\n")
            return f"{pad}assign_op(&({cell}), {names.rs_str(op)}, {val})?;\n"
        if cls == "AtAssignStmt":
            target = _g(st, "target")
            if not self.is_assignable(target):
                if self.strict:
                    self.fail(st, f"@:= target is not an lvalue: {_cls(target)}")
                return pad + 'return Err(Signal::exn("UNSUPPORTED_LVALUE"));\n'
            cell = self.compile_cell(target)
            key = self.compile_expr(_g(st, "index"))
            val = self.compile_expr(_g(st, "value"))
            # Nested `@:= [k1] [k2] v`: descend through index_cell.
            for extra in _g(st, "extra_indexes", []) or []:
                cell = f"index_cell(&({cell}), {key})?"
                key = self.compile_expr(extra)
            return f"{pad}at_assign(&({cell}), {key}, {val})?;\n"
        if cls == "IfStmt":
            return self._compile_if(st, ind)
        if cls == "WhileStmt":
            cond = self.compile_expr(_g(st, "cond"))
            body = self.compile_body(_g(st, "body", []), ind + 8)
            return f"{pad}while as_bool(&({cond}))? {{\n{body}{pad}}}\n"
        if cls == "RepeatStmt":
            body = self.compile_body(_g(st, "body", []), ind + 8)
            cond = self.compile_expr(_g(st, "cond"))
            return (f"{pad}loop {{\n{body}"
                    f"{pad}    if as_bool(&({cond}))? {{ break; }}\n"
                    f"{pad}}}\n")
        if cls == "ForStmt":
            return self._compile_for(st, ind)
        if cls == "CaseStmt":
            return self._compile_case(st, ind)
        if cls == "BlockStmt":
            return self._compile_block(st, ind)
        if cls == "ReturnStmt":
            return self._compile_return(st, ind)
        if cls == "RaiseStmt":
            ex = _g(st, "exception")
            if (_cls(ex) == "Name" and self.lookup(_g(ex, "name", "")) is None
                    and _g(ex, "name", "") not in self.global_by_name):
                ename = _g(ex, "name", "")
                return f"{pad}return Err(Signal::exn({names.rs_str(ename)}));\n"
            ex_code = self.compile_expr(ex)
            return f"{pad}return Err(Signal::exn(&to_str(&({ex_code}))?));\n"
        if cls == "AssertStmt":
            cond = self.compile_expr(_g(st, "cond"))
            return (f"{pad}if !as_bool(&({cond}))? {{\n"
                    f"{pad}    return Err(Signal::exn(\"ASSERTION_ERROR\"));\n"
                    f"{pad}}}\n")
        if cls == "ExprStmt":
            ex = _g(st, "expr")
            ecls = _cls(ex)
            if ecls == "Name":
                code = self._compile_call_stmt(_g(ex, "name", ""), [], ex)
                return _indent(self._terminate_stmt(code), ind) + "\n"
            if ecls == "Call":
                code = self._compile_call_stmt(_g(ex, "name", ""), list(_g(ex, "args", []) or []), ex)
                return _indent(self._terminate_stmt(code), ind) + "\n"
            code = self.compile_expr(ex)
            return f"{pad}let _ = {code};\n"
        return self._unsupported_stmt(st, ind)

    @staticmethod
    def _terminate_stmt(code: str) -> str:
        s = code.rstrip()
        if s.endswith(";") or s.endswith("}"):
            return code
        return code + ";"

    def _unsupported_stmt(self, st: Any, ind: int) -> str:
        pad = " " * ind
        if self.strict:
            self.fail(st, f"unsupported statement: {_cls(st)}")
        return f'{pad}return Err(Signal::exn({names.rs_str("UNSUPPORTED:" + _cls(st))}));\n'

    def _compile_if(self, st: Any, ind: int) -> str:
        pad = " " * ind
        branches = list(_g(st, "branches", []) or [])
        else_body = _g(st, "else_body")
        out: list[str] = []
        if not branches:
            if else_body:
                out.append(pad + "{\n")
                out.append(self.compile_body(else_body, ind + 4))
                out.append(pad + "}\n")
            return "".join(out)
        for bi, br in enumerate(branches):
            cond, body = br[0], br[1]
            ccode = self.compile_expr(cond)
            bcode = self.compile_body(body, ind + 4)
            if bi == 0:
                out.append(f"{pad}if as_bool(&({ccode}))? {{\n{bcode}{pad}}}")
            else:
                out.append(f" else if as_bool(&({ccode}))? {{\n{bcode}{pad}}}")
        if else_body is not None:
            ecode = self.compile_body(else_body, ind + 4)
            out.append(f" else {{\n{ecode}{pad}}}")
        out.append("\n")
        return "".join(out)

    def _compile_case(self, st: Any, ind: int) -> str:
        pad = " " * ind
        subj = self.compile_expr(_g(st, "expr"))
        whens = list(_g(st, "whens", []) or [])
        otherwise = _g(st, "otherwise")
        body = [f"{pad}    let rs7_case = {subj};"]
        if not whens:
            body.append(f"{pad}    let _ = rs7_case;")
            if otherwise:
                body.append(self.compile_body(otherwise, ind + 4).rstrip("\n"))
        else:
            chain = []
            for wi, ent in enumerate(whens):
                wval, wbody = ent[0], ent[1]
                wcode = self.compile_expr(wval)
                wb = self.compile_body(wbody, ind + 8).rstrip("\n")
                head = "if" if wi == 0 else "} else if"
                chain.append(
                    f"{pad}    {head} as_bool(&op_bin(\"in\", rs7_case.clone(), {wcode})?)? {{\n"
                    f"{wb}\n"
                )
            if otherwise is not None:
                ob = self.compile_body(otherwise, ind + 8).rstrip("\n")
                chain.append(f"{pad}    }} else {{\n{ob}\n{pad}    }}\n")
            else:
                chain.append(f"{pad}    }}\n")
            body.append("".join(chain).rstrip("\n"))
        return f"{pad}{{\n" + "\n".join(body) + f"\n{pad}}}\n"

    def _compile_block(self, st: Any, ind: int) -> str:
        pad = " " * ind
        body = list(_g(st, "body", []) or [])
        catches = list(_g(st, "catches", []) or [])
        otherwise = _g(st, "otherwise")
        self.closure_depth += 1
        try:
            bcode = self.compile_body(body, ind + 8)
        finally:
            self.closure_depth -= 1
        lines = [
            f"{pad}{{",
            f"{pad}    let rs7_block: RtResult<Rs7Control> = (|| -> RtResult<Rs7Control> {{",
            bcode.rstrip("\n"),
            f"{pad}        Ok(Rs7Control::Normal)",
            f"{pad}    }})();",
            f"{pad}    match rs7_block {{",
            f"{pad}        Ok(Rs7Control::Normal) => {{}}",
        ]
        if self.closure_depth > 0:
            lines.append(f"{pad}        Ok(Rs7Control::Return(_rs7_v)) => {{ return Ok(Rs7Control::Return(_rs7_v)); }}")
        elif self.func_kind == "proc":
            lines.append(f"{pad}        Ok(Rs7Control::Return(_rs7_v)) => {{ return Ok(()); }}")
        else:
            lines.append(f"{pad}        Ok(Rs7Control::Return(rs7_v)) => {{ return Ok(rs7_v); }}")
        lines.append(f"{pad}        Err(Signal::Exn(ref rs7_exn)) => {{")
        if catches:
            for ci, ent in enumerate(catches):
                ename, cbody = ent[0], ent[1]
                ccode = self.compile_body(cbody, ind + 16).rstrip("\n")
                kw = "if" if ci == 0 else "} else if"
                lines.append(f"{pad}            {kw} rs7_exn == {names.rs_str(ename)} {{")
                lines.append(ccode)
            if otherwise is not None:
                ocode = self.compile_body(otherwise, ind + 16).rstrip("\n")
                lines.append(f"{pad}            }} else {{")
                lines.append(ocode)
                lines.append(f"{pad}            }}")
            else:
                lines.append(f"{pad}            }} else {{")
                lines.append(f"{pad}                return Err(Signal::exn(rs7_exn));")
                lines.append(f"{pad}            }}")
        else:
            if otherwise is not None:
                ocode = self.compile_body(otherwise, ind + 16).rstrip("\n")
                lines.append(ocode)
            else:
                lines.append(f"{pad}            return Err(Signal::exn(rs7_exn));")
        lines.append(f"{pad}        }}")
        lines.append(f"{pad}        Err(rs7_exit) => {{ return Err(rs7_exit); }}")
        lines.append(f"{pad}    }}")
        lines.append(f"{pad}}}")
        return "\n".join(lines) + "\n"

    def _compile_for(self, st: Any, ind: int) -> str:
        if bool(_g(st, "container", False)):
            return self._compile_for_container(st, ind)
        return self._compile_for_numeric(st, ind)

    def _compile_for_numeric(self, st: Any, ind: int) -> str:
        pad = " " * ind
        var = _g(st, "var")
        direction = _g(st, "direction", "to") or "to"
        start = _g(st, "start")
        end = _g(st, "end")
        step = _g(st, "step")
        until = _g(st, "until")
        body = list(_g(st, "body", []) or [])
        if not var:
            var = "_loop"
        cell = names.local_name(var)
        start_code = self.compile_expr(start)
        end_code = self.compile_expr(end)
        step_code = self.compile_expr(step) if step is not None else "v_int(1)"
        var_ty = self.infer_type(start) if start is not None else Ty("unknown", "?")
        ordinal_loop = step is None and (var_ty.kind == "enum"
                                         or (var_ty.kind == "named" and var_ty.name in ("boolean", "char")))
        # Seed7 assigns the (existing) loop variable: after the loop it holds
        # the first out-of-range value (or the start value for an empty range).
        existing = self.lookup(var)
        global_info = self.global_by_name.get(var) if existing is None else None
        shadow = existing is None and global_info is None
        dotted_cell = None
        if "." in var:
            bname, fname = var.split(".", 1)
            bvi = self.lookup(bname)
            if bvi is not None:
                dotted_cell = f"field_cell(&({bvi.cell}.clone()), {names.rs_str(fname)})?"
                shadow = False
        if dotted_cell is not None:
            cell_expr = dotted_cell
        elif existing is not None:
            cell_expr = f"{existing.cell}.clone()"
        elif global_info is not None:
            cell_expr = f"g.{global_info.field}.clone()"
        else:
            cell_expr = cell
        self.push_scope()
        try:
            if shadow:
                self.add_var(VarInfo(var, cell, INTEGER, "loop"))
            until_code = self.compile_expr(until) if until is not None else None
            body_code = self.compile_body(body, ind + 8)
        finally:
            self.pop_scope()
        lines = [f"{pad}{{",]
        if shadow:
            lines.append(f"{pad}    let {cell}: Cell = cell_new({start_code});")
        else:
            lines.append(f"{pad}    set(&({cell_expr}), {start_code});")
        if ordinal_loop:
            brk_op = "<" if direction == "downto" else ">"
            step_delta = -1 if direction == "downto" else 1
            lines += [
                f"{pad}    let rs7_limit_o: i64 = ord_of(&({end_code}))?;",
                f"{pad}    loop {{",
                f"{pad}        let rs7_cur_o: i64 = ord_of(&read(&({cell_expr})))?;",
                f"{pad}        if rs7_cur_o {brk_op} rs7_limit_o {{ break; }}",
            ]
            if until_code is not None:
                lines.append(f"{pad}        if as_bool(&({until_code}))? {{ break; }}")
            if body_code:
                lines.append(body_code.rstrip("\n"))
            lines.append(
                f"{pad}        {{ let rs7_o: i64 = ord_of(&read(&({cell_expr})))?; "
                f"if rs7_o == rs7_limit_o {{ break; }} "
                f"set(&({cell_expr}), from_ord(&read(&({cell_expr})), rs7_o + ({step_delta}))?); }}")
            lines.append(f"{pad}    }}")
            lines.append(f"{pad}}}")
            return "\n".join(lines) + "\n"
        cmp_op = "<" if direction == "downto" else ">"
        upd_op = "-" if direction == "downto" else "+"
        lines += [
            f"{pad}    let rs7_limit: Value = {end_code};",
            f"{pad}    let rs7_step: Value = {step_code};",
            f"{pad}    loop {{",
            f"{pad}        if as_bool(&op_bin(\"{cmp_op}\", read(&({cell_expr})), rs7_limit.clone())?)? {{ break; }}",
        ]
        if until_code is not None:
            lines.append(f"{pad}        if as_bool(&({until_code}))? {{ break; }}")
        if body_code:
            lines.append(body_code.rstrip("\n"))
        if until_code is not None:
            # With an until clause Seed7 does not increment past the last
            # processed value (checked against the limit after the body).
            lines.append(f"{pad}        if as_bool(&op_bin(\"=\", read(&({cell_expr})), rs7_limit.clone())?)? {{ break; }}")
        lines.append(f"{pad}        set(&({cell_expr}), op_bin(\"{upd_op}\", read(&({cell_expr})), rs7_step.clone())?);")
        lines.append(f"{pad}    }}")
        lines.append(f"{pad}}}")
        return "\n".join(lines) + "\n"

    def _compile_for_container(self, st: Any, ind: int) -> str:
        pad = " " * ind
        var = _g(st, "var")
        key_var = _g(st, "key_var")
        until = _g(st, "until")
        expr = _g(st, "expr")
        body = list(_g(st, "body", []) or [])
        container_ty = self.infer_type(expr)
        expr_code = self.compile_expr(expr)
        var_ty: Ty = Ty("unknown", "?")
        key_ty: Ty = Ty("unknown", "?")
        if container_ty.kind == "array":
            var_ty = container_ty.elem or Ty("unknown", "?")
            key_ty = INTEGER
        elif container_ty.kind == "hash":
            var_ty = container_ty.elem or Ty("unknown", "?")
            key_ty = container_ty.key or Ty("unknown", "?")
        elif container_ty.kind == "set":
            var_ty = container_ty.elem or Ty("unknown", "?")
            key_ty = var_ty
        elif container_ty.kind == "named" and container_ty.name == "string":
            var_ty = CHAR
            key_ty = INTEGER
        self.push_scope()
        try:
            if var:
                self.add_var(VarInfo(var, names.local_name(var), var_ty, "loop"))
            if key_var:
                self.add_var(VarInfo(key_var, names.local_name(key_var), key_ty, "loop"))
            until_code = self.compile_expr(until) if until is not None else None
            body_code = self.compile_body(body, ind + 8)
        finally:
            self.pop_scope()
        lines = [f"{pad}{{"]
        if var and key_var:
            lines.append(f"{pad}    let rs7_items = iterate_pairs(&({expr_code}))?;")
            lines.append(f"{pad}    for (rs7_val, rs7_key) in rs7_items {{")
            lines.append(f"{pad}        let {names.local_name(var)}: Cell = cell_new(rs7_val);")
            lines.append(f"{pad}        let {names.local_name(key_var)}: Cell = cell_new(rs7_key);")
        elif var:
            lines.append(f"{pad}    let rs7_items = iterate_values(&({expr_code}))?;")
            lines.append(f"{pad}    for rs7_item in rs7_items {{")
            lines.append(f"{pad}        let {names.local_name(var)}: Cell = cell_new(rs7_item);")
        elif key_var:
            lines.append(f"{pad}    let rs7_items = iterate_keys(&({expr_code}))?;")
            lines.append(f"{pad}    for rs7_item in rs7_items {{")
            lines.append(f"{pad}        let {names.local_name(key_var)}: Cell = cell_new(rs7_item);")
        else:
            lines.append(f"{pad}    let rs7_items = iterate_values(&({expr_code}))?;")
            lines.append(f"{pad}    for rs7_item in rs7_items {{")
            lines.append(f"{pad}        let _ = rs7_item;")
        if until_code is not None:
            lines.append(f"{pad}        if as_bool(&({until_code}))? {{ break; }}")
        if body_code:
            lines.append(body_code.rstrip("\n"))
        lines.append(f"{pad}    }}")
        lines.append(f"{pad}}}")
        return "\n".join(lines) + "\n"

    def _compile_return(self, st: Any, ind: int) -> str:
        pad = " " * ind
        if self.func_kind == "init":
            if self.strict:
                self.fail(st, "return statement outside a function")
            return pad + 'return Err(Signal::exn("UNSUPPORTED_RETURN"));\n'
        val = _g(st, "value")
        if getattr(self, "in_chunk", False) and self.closure_depth == 0:
            parts = []
            if self.func_kind != "proc" and val is not None:
                vcode = self.compile_expr(val)
                if self.result_cell is not None:
                    parts.append(f"{pad}set(&{self.result_cell}, {vcode});\n")
                elif self.chunk_retval_cell is not None:
                    parts.append(f"{pad}set(&{self.chunk_retval_cell}, {vcode});\n")
            parts.append(f"{pad}assign_op(&({self.chunk_ret_cell}), \":=\", v_bool(true))?;\n")
            parts.append(f"{pad}return Ok(());\n")
            return "".join(parts)
        if self.func_kind == "proc":
            if self.closure_depth > 0:
                return f"{pad}return Ok(Rs7Control::Return(v_void()));\n"
            return f"{pad}return Ok(());\n"
        if val is not None:
            vcode = self.compile_expr(val)
            if self.result_cell is not None:
                val_expr = f"{{ set(&{self.result_cell}, {vcode}); read(&{self.result_cell}) }}"
            else:
                val_expr = vcode
        else:
            if self.result_cell is not None:
                val_expr = f"read(&{self.result_cell})"
            else:
                val_expr = self.default_expr_for_ty(self.ret_ty)
        if self.closure_depth > 0:
            return f"{pad}return Ok(Rs7Control::Return({val_expr}));\n"
        return f"{pad}return Ok({val_expr});\n"

    # ------------------------------------------------------------ lvalues
    def is_assignable(self, expr: Any) -> bool:
        cls = _cls(expr)
        if cls == "Name":
            name = _g(expr, "name", "")
            vi = self.lookup(name)
            if vi is not None:
                return vi.mode != "thunk"
            return name in self.global_by_name
        if cls == "Field":
            base = _g(expr, "base")
            if _cls(base) == "Name":
                bname = _g(base, "name", "")
                if (self.lookup(bname) is None and bname not in self.global_by_name
                        and self.resolve_type_string(bname) is not None):
                    return False
            return self.is_assignable(base)
        if cls == "Index":
            idx = _g(expr, "index")
            if _cls(idx) == "Binary" and _g(idx, "op", "") == "default":
                return False
            return self.is_assignable(_g(expr, "base"))
        return False

    def is_addressable(self, expr: Any) -> bool:
        return self.is_assignable(expr)

    def compile_cell(self, expr: Any) -> str:
        cls = _cls(expr)
        if cls == "Name":
            name = _g(expr, "name", "")
            vi = self.lookup(name)
            if vi is not None:
                return f"{vi.cell}.clone()"
            gi = self.global_by_name.get(name)
            if gi is not None:
                return f"g.{gi.field}.clone()"
            if self.strict:
                self.fail(expr, f"unknown variable '{name}'")
            return "cell_empty()"
        if cls == "Field":
            if not self.is_assignable(expr):
                if self.strict:
                    self.fail(expr, "field base is not an lvalue")
                return "cell_empty()"
            bc = self.compile_cell(_g(expr, "base"))
            return f"field_cell(&({bc}), {names.rs_str(_g(expr, 'name', ''))})?"
        if cls == "Index":
            if not self.is_assignable(expr):
                if self.strict:
                    self.fail(expr, "index target is not an lvalue")
                return "cell_empty()"
            bc = self.compile_cell(_g(expr, "base"))
            idx_code = self.compile_expr(_g(expr, "index"))
            return f"index_cell(&({bc}), {idx_code})?"
        if self.strict:
            self.fail(expr, f"expression is not assignable: {cls}")
        return "cell_empty()"

    # ------------------------------------------------------------ expressions
    def compile_expr(self, expr: Any) -> str:
        if expr is None:
            return "v_void()"
        cls = _cls(expr)
        if cls == "Literal":
            return self._compile_literal(expr)
        if cls == "AtAssignStmt":
            cell = self.compile_cell(_g(expr, "target"))
            key = self.compile_expr(_g(expr, "index"))
            val = self.compile_expr(_g(expr, "value"))
            for extra in _g(expr, "extra_indexes", []) or []:
                cell = f"index_cell(&({cell}), {key})?"
                key = self.compile_expr(extra)
            return ("(|| -> RtResult<Value> { let rs7_tgt: Cell = " + cell +
                    "; at_assign(&(rs7_tgt.clone()), " + key + ", " + val +
                    ")?; Ok(read(&rs7_tgt)) })()?")
        if cls == "Name":
            return self._compile_name(expr)
        if cls == "Unary":
            return self._compile_unary(expr)
        if cls == "Binary":
            return self._compile_binary(expr)
        if cls == "Ternary":
            cond = self.compile_expr(_g(expr, "cond"))
            a = self.compile_expr(_g(expr, "then_expr"))
            b = self.compile_expr(_g(expr, "else_expr"))
            return f"if as_bool(&({cond}))? {{ {a} }} else {{ {b} }}"
        if cls == "Call":
            return self._compile_call_value(_g(expr, "name", ""), list(_g(expr, "args", []) or []), expr)
        if cls == "Index":
            return self._compile_index(expr)
        if cls == "Slice":
            return self._compile_slice(expr)
        if cls == "Field":
            return self._compile_field(expr)
        if cls == "GroupExpr":
            gelems = list(_g(expr, "elements", []) or [])
            return self.compile_expr(gelems[0]) if gelems else "v_void()"
        if cls == "HashEntry":
            return "v_void()"
        if cls == "ArrayLit":
            return self._compile_array_lit(expr)
        if cls == "ArrayGen":
            return self._compile_array_gen(expr)
        if cls == "SetLit":
            return self._compile_set_lit(expr)
        if cls == "RangeExpr":
            a = self.compile_expr(_g(expr, "start"))
            b = self.compile_expr(_g(expr, "end"))
            return f"make_set_range({a}, {b})?"
        if self.strict:
            self.fail(expr, f"unsupported expression: {cls}")
        return f'call_builtin(vm, {names.rs_str("UNSUPPORTED:" + cls)}, Vec::new())?'

    @staticmethod
    def _action_ord(action_name: str) -> int:
        return zlib.crc32(action_name.encode("utf-8")) & 0x7FFFFFFF

    def _compile_literal(self, expr: Any) -> str:
        kind = _g(expr, "kind", "")
        val = _g(expr, "value")
        if kind == "int":
            try:
                n = int(val)
            except Exception:
                n = 0
            if n == -(1 << 63):
                return "v_int(i64::MIN)"
            if -(1 << 63) <= n <= (1 << 63) - 1:
                return f"v_int({n})"
            return f"v_bigint({names.rs_str(str(n))})"
        if kind == "bigint":
            s = str(val).replace("_", "")
            return f"v_bigint({names.rs_str(s)})"
        if kind == "float":
            try:
                f = float(val)
            except Exception:
                f = 0.0
            if math.isnan(f):
                return "v_float(f64::NAN)"
            if math.isinf(f):
                return "v_float(f64::INFINITY)" if f > 0 else "v_float(f64::NEG_INFINITY)"
            r = repr(f)
            if "e" not in r and "E" not in r and "." not in r:
                r += ".0"
            return f"v_float({r})"
        if kind == "bool":
            return "v_bool(true)" if bool(val) else "v_bool(false)"
        if kind == "char":
            if isinstance(val, int):
                try:
                    ch = chr(val)
                except Exception:
                    ch = "\x00"
            else:
                ch = str(val) if val is not None else "\x00"
            return f"v_char({names.rs_char(ch)})"
        if kind == "string":
            s = "" if val is None else str(val)
            return f"v_string({names.rs_str(s)})"
        if kind == "null":
            return "v_void()"
        if kind == "action":
            return (f"Value::Enum({names.rs_str('action')}.to_string(), "
                    f"{self._action_ord(str(val))})")
        if isinstance(val, bool):
            return "v_bool(true)" if val else "v_bool(false)"
        if isinstance(val, int):
            return f"v_int({val})"
        if isinstance(val, float):
            return self._compile_literal(type("L", (), {"kind": "float", "value": val})())
        if isinstance(val, str):
            return f"v_string({names.rs_str(val)})"
        return "v_void()"

    def _compile_name(self, expr: Any) -> str:
        name = _g(expr, "name", "")
        vi = self.lookup(name)
        if vi is not None:
            if vi.mode == "thunk":
                return f"{vi.cell}(vm, g)?"
            return f"read(&{vi.cell})"
        gi = self.global_by_name.get(name)
        if gi is not None:
            return f"read(&g.{gi.field})"
        ev = self.types.enum_values.get(name)
        if ev is not None:
            return f"Value::Enum({names.rs_str(ev[0])}.to_string(), {ev[1]})"
        # Marker symbols (e.g. play(ROUND) is func ... play(ROUND)):
        # undeclared symbolic names used only for overload dispatch.
        marker_ord = getattr(self, "_marker_ord", None)
        if marker_ord is None:
            marker_ord = {}
            for _fis in self.funcs_by_name.values():
                for _fi in _fis:
                    for _p in _fi.params:
                        if _g(_p, "mode", "") == "marker":
                            marker_ord.setdefault(_g(_p, "name", ""), len(marker_ord))
            self._marker_ord = marker_ord
        if name in marker_ord:
            return (f"Value::Enum({names.rs_str('symbol')}.to_string(), "
                    f"{marker_ord[name]})")
        cands = [fi for fi in self.funcs_by_name.get(name, []) if len(fi.params) == 0 and not fi.is_proc]
        if cands:
            return self._compile_call_value(name, [], expr)
        if self.is_type_name(name):
            return f"make_type_value({names.rs_str(name)})"
        return f"rs7_const_or_nullary(vm, {names.rs_str(name)})?"

    def _compile_unary(self, expr: Any) -> str:
        op = _g(expr, "op", "")
        inner = _g(expr, "expr")
        cands = [fi for fi in self.operators.get(op, []) if len(fi.params) == 1 and not fi.is_proc]
        if cands:
            return self._compile_user_op_dispatch(op, [inner], cands, expr, unary=True)
        ival = self.compile_expr(inner)
        return f"op_un({names.rs_str(op)}, {ival})?"

    def _compile_binary(self, expr: Any) -> str:
        op = _g(expr, "op", "")
        left = _g(expr, "left")
        right = _g(expr, "right")
        if op == "times" and _cls(left) == "Name":
            # Typed array generator: ArrayType times value
            tname = _g(left, "name", "")
            if tname in self.types.enums and self.lookup(tname) is None:
                # EnumType times value: array over all enum ordinals.
                cnt = len(self.types.enums.get(tname, []) or [])
                if cnt > 0:
                    rc = self.compile_expr(right)
                    hint = self.elem_hint(self.infer_type(right))
                    return (f"array_gen_range(v_int(0), v_int({cnt - 1}), {rc}, "
                            f"{names.rs_str(hint)})?")
            decl = self.types.decls.get(tname)
            tref = _g(decl, "type") if decl is not None else None
            if tref is not None and _g(tref, "kind") == "array":
                idx = _g(tref, "index")
                lo = hi = None
                if idx is not None and _g(idx, "kind") == "subrange":
                    lo = self._const_int_expr(_g(idx, "low"))
                    hi = self._const_int_expr(_g(idx, "high"))
                if lo is not None and hi is not None:
                    rc = self.compile_expr(right)
                    elem_tr = _g(tref, "elem")
                    hint = self.elem_hint(self.resolve_tr(elem_tr)) if elem_tr is not None else ""
                    return (f"array_gen_range(v_int({lo}), v_int({hi}), {rc}, "
                            f"{names.rs_str(hint)})?")
        if op == "conv":
            if _cls(left) == "Name":
                tname = _g(left, "name", "")
                if tname in self.types.enums:
                    rv = self.compile_expr(right)
                    cnt = len(self.types.enums.get(tname, []) or [])
                    return ('({ let rs7_av: Value = ' + rv + '; let rs7_cv: Value = call_builtin(vm, "integer", vec![Arg::Val(rs7_av)])?; '
                            'let rs7_n = match rs7_cv { Value::Int(n) => n, _ => 0 }; '
                            'if rs7_n < 0 || rs7_n >= ' + str(cnt) + ' { return Err(Signal::exn("RANGE_ERROR")); } '
                            'Ok::<Value, Signal>(Value::Enum(' + names.rs_str(tname) + '.to_string(), rs7_n)) })?')
                if tname in ("float", "flt") and self.infer_type(right).canon == "bin16":
                    rv = self.compile_expr(right)
                    return ('({ let rs7_cv: Value = ' + rv + '; call_builtin(vm, "float16b", vec![Arg::Val(rs7_cv)])? })')
                if tname in ("boolean", "integer", "float", "flt", "char", "string", "bigInteger",
                             "rational", "bigRational", "complex", "bin64", "bin32", "EXCEPTION",
                             "bitset", "set"):
                    rv = self.compile_expr(right)
                    return ('({ let rs7_cv: Value = ' + rv + '; call_builtin(vm, ' +
                            names.rs_str(tname) + ', vec![Arg::Val(rs7_cv)])? })')
        if op == "parse" and _cls(left) == "Name":
            tname = _g(left, "name", "")
            if self.lookup(tname) is None and tname not in self.global_by_name:
                rv = self.compile_expr(right)
                return ('({ let rs7_cv: Value = ' + rv + '; call_builtin(vm, ' +
                        names.rs_str(tname) + ', vec![Arg::Val(rs7_cv)])? })')
        if op == ":=" and _cls(left) == "Field" and _g(left, "name", "") == "bufferChar":
            bty = self.infer_type(_g(left, "base"))
            if bty.canon == "file" or bty.kind == "unknown":
                if self.is_assignable(_g(left, "base")):
                    bcell = self.compile_cell(_g(left, "base"))
                    rcode = self.compile_expr(right)
                    return ("(|| -> RtResult<Value> { let rs7_bc: Cell = " + bcell +
                            "; let rs7_bv: Value = " + rcode +
                            "; set_buffer_char(&rs7_bc, &rs7_bv)?; Ok(rs7_bv) })()?")
        if op in (":=", "+:=", "-:=", "*:=", "/:=", "<<:=", ">>:=", "&:=", "><:=", "|:="):
            if self.is_assignable(left):
                cell = self.compile_cell(left)
                val = self.compile_expr(right)
                return ("(|| -> RtResult<Value> { let rs7_av: Value = " + val +
                        "; assign_op(&(" + cell + "), " + names.rs_str(op) +
                        ", rs7_av.clone())?; Ok(rs7_av) })()?")
            if self.strict:
                self.fail(expr, "assignment expression target is not assignable")
            return f'call_builtin(vm, "UNSUPPORTED_ASSIGN_EXPR", Vec::new())?'
        if op in ("and", "or"):
            # Flatten long chains into a sequential short-circuit block so
            # rustc does not choke on deeply nested expressions.
            operands = []

            def _collect(e):
                if _cls(e) == "Binary" and _g(e, "op", "") == op:
                    _collect(_g(e, "left"))
                    _collect(_g(e, "right"))
                else:
                    operands.append(e)

            _collect(expr)
            lines = [f"let rs7_bc0: Value = {self.compile_expr(operands[0])};",
                     "let mut rs7_br: bool = as_bool(&rs7_bc0)?;"]
            cond = "rs7_br" if op == "and" else "!rs7_br"
            for i, operand in enumerate(operands[1:], start=1):
                lines.append(
                    f"if {cond} {{ let rs7_bc{i}: Value = {self.compile_expr(operand)}; "
                    f"rs7_br = as_bool(&rs7_bc{i})?; }}")
            lines.append("v_bool(rs7_br)")
            return "({\n" + _indent("\n".join(lines), 4) + "\n})"
        if op == "default":
            if self.strict:
                self.fail(expr, "'default' is only supported as an index expression")
            lc = self.compile_expr(left)
            rc = self.compile_expr(right)
            return f"op_bin(\"default\", {lc}, {rc})?"
        cands = [fi for fi in self.operators.get(op, []) if len(fi.params) == 2 and not fi.is_proc]
        if cands:
            return self._compile_user_op_dispatch(op, [left, right], cands, expr, unary=False)
        lc = self.compile_expr(left)
        rc = self.compile_expr(right)
        return f"op_bin({names.rs_str(op)}, {lc}, {rc})?"

    def _compile_user_op_dispatch(self, op: str, args: list[Any], cands: list[FuncInfo],
                                   node: Any, unary: bool) -> str:
        viable = []
        for fi in cands:
            all_yes = True
            exact = 0
            ok = True
            for i, p in enumerate(fi.params[:len(args)]):
                aty = self.infer_type(args[i])
                pty = self.resolve_tr(_g(p, "type"))
                c = self.types.compat(aty, pty)
                if c == "no":
                    ok = False
                    break
                if c != "yes":
                    all_yes = False
                if aty.canon == pty.canon:
                    exact += 1
            if ok and len(fi.params) == len(args):
                viable.append((fi, all_yes, exact))
        if viable:
            viable.sort(key=lambda t: (-t[2], t[0].index))
            if len(viable) == 1 and viable[0][1]:
                return self._emit_direct_user_call_value(viable[0][0], args, node)
            fis = [t[0] for t in viable]
            return self._emit_dispatch_value("op", op, fis, args, node, unary=unary)
        lc = self.compile_expr(args[0]) if args else "v_void()"
        if unary:
            return f"op_un({names.rs_str(op)}, {lc})?"
        rc = self.compile_expr(args[1]) if len(args) > 1 else "v_void()"
        return f"op_bin({names.rs_str(op)}, {lc}, {rc})?"

    def _compile_index(self, expr: Any) -> str:
        base = _g(expr, "base")
        idx = _g(expr, "index")
        if _cls(idx) == "Binary" and _g(idx, "op", "") == "default":
            base_code = self.compile_expr(base)
            idx_code = self.compile_expr(_g(idx, "left"))
            fb_code = self.compile_expr(_g(idx, "right"))
            return (
                "{ let rs7_base = " + base_code + "; "
                + "let rs7_idx = " + idx_code + "; "
                + "match index_get(&rs7_base, rs7_idx) { "
                + "Ok(rs7_v) => rs7_v, "
                + 'Err(Signal::Exn(ref rs7_e)) if rs7_e == "INDEX_ERROR" || rs7_e == "RANGE_ERROR" => { ' + fb_code + " }, "
                + "Err(rs7_e) => return Err(rs7_e), } }"
            )
        base_code = self.compile_expr(base)
        idx_code = self.compile_expr(idx)
        return f"index_get(&({base_code}), {idx_code})?"

    def _compile_slice(self, expr: Any) -> str:
        base_code = self.compile_expr(_g(expr, "base"))
        kind = _g(expr, "kind", "..")
        start = _g(expr, "start")
        end = _g(expr, "end")
        length = _g(expr, "length")
        s_code = "None" if start is None else f"Some({self.compile_expr(start)})"
        e_code = "None" if end is None else f"Some({self.compile_expr(end)})"
        l_code = "None" if length is None else f"Some({self.compile_expr(length)})"
        return f"slice_get(&({base_code}), {names.rs_str(kind)}, {s_code}, {e_code}, {l_code})?"

    def _compile_field(self, expr: Any) -> str:
        base = _g(expr, "base")
        fname = _g(expr, "name", "")
        if _cls(base) == "Name":
            bname = _g(base, "name", "")
            gi = self.global_by_name.get(bname + "." + fname)
            if gi is not None and self.lookup(bname) is None:
                return f"read(&g.{gi.field})"
            if bname == "program" and fname == "EMPTY" and self.lookup(bname) is None:
                return "make_program_empty()"
            if self.lookup(bname) is None and bname not in self.global_by_name:
                if fname in ("first", "last") and bname in self.types.enums:
                    vals = self.types.enums.get(bname, []) or []
                    ordv = 0 if fname == "first" else max(0, len(vals) - 1)
                    return f"Value::Enum({names.rs_str(bname)}.to_string(), {ordv})"
                if fname == "value":
                    if bname in self.types.enums:
                        return f"Value::Enum({names.rs_str(bname)}.to_string(), 0)"
                    dflt = self.default_expr_for_type_name(bname)
                    if dflt is not None:
                        return dflt
                ty = self.resolve_type_string(bname)
                if ty is not None:
                    if fname == "value":
                        return self.default_expr_for_ty(ty)
                    return f"rs7_const_or_nullary(vm, {names.rs_str(bname + '.' + fname)})?"
                if fname == "value":
                    # Type from a skipped standard library (e.g. fileMode):
                    # fall back to the runtime's default value for the name.
                    return f"default_value({names.rs_str(bname)})?"
        base_code = self.compile_expr(base)
        return f"field_get(&({base_code}), {names.rs_str(fname)})?"

    def _flatten_lit_elems(self, elems):
        out = []
        for e in elems:
            if _cls(e) == "GroupExpr":
                out.extend(self._flatten_lit_elems(list(_g(e, "elements", []) or [])))
            else:
                out.append(e)
        return out

    def _array_start_code(self, start: Any) -> str:
        if start is None:
            return "v_int(1)"
        if _cls(start) == "Name":
            sname = _g(start, "name", "")
            if self.is_type_name(sname) and self.lookup(sname) is None:
                # Bare type name as index type: start at its default
                # (boolean -> FALSE, char -> ' ', integer -> 0).
                dflt = self.default_expr_for_type_name(sname)
                if dflt is not None:
                    return dflt
        return self.compile_expr(start)

    def _compile_array_lit(self, expr: Any) -> str:
        elems = self._flatten_lit_elems(list(_g(expr, "elements", []) or []))
        if elems and _cls(elems[0]) == "HashEntry":
            khint = self.elem_hint(self.infer_type(_g(elems[0], "key")))
            vhint = self.elem_hint(self.infer_type(_g(elems[0], "value")))
            lines = [f"let rs7_h: Cell = cell_new(make_hash({names.rs_str(khint)}, {names.rs_str(vhint)}));"]
            for ent in elems:
                if _cls(ent) == "HashEntry":
                    kc = self.compile_expr(_g(ent, "key"))
                    vc = self.compile_expr(_g(ent, "value"))
                    lines.append(f"hash_insert_unique(&rs7_h, {kc}, {vc})?;")
            lines.append("read(&rs7_h)")
            return _block(lines)
        start = _g(expr, "start")
        start_code = self._array_start_code(start)
        hint = ""
        tname = _g(expr, "type_name", "") or ""
        if start is None and tname:
            decl = self.types.decls.get(tname)
            tref = _g(decl, "type") if decl is not None else None
            if tref is not None and _g(tref, "kind") == "array":
                idx = _g(tref, "index")
                if idx is not None and _g(idx, "kind") == "subrange":
                    lo = self._const_int_expr(_g(idx, "low"))
                    if lo is not None:
                        start_code = f"v_int({lo})"
                elem_tr = _g(tref, "elem")
                if elem_tr is not None:
                    hint = self.elem_hint(self.resolve_tr(elem_tr)) or hint
        if elems:
            hint = self.elem_hint(self.infer_type(elems[0]))
        if len(elems) <= 6:
            elem_codes = ", ".join(self.compile_expr(e) for e in elems)
            vec = "Vec::new()" if not elems else f"vec![{elem_codes}]"
            return f"make_array({start_code}, {vec}, {names.rs_str(hint)})?"
        lines = [
            f"let rs7_start: Value = {start_code};",
            f"let mut rs7_elems: Vec<Value> = Vec::with_capacity({len(elems)});",
        ]
        for e in elems:
            lines.append(f"rs7_elems.push({self.compile_expr(e)});")
        lines.append(f"make_array(rs7_start, rs7_elems, {names.rs_str(hint)})?")
        return _block(lines)

    def _compile_array_gen(self, expr: Any) -> str:
        start = _g(expr, "start")
        start_code = None
        tname = _g(expr, "type_name", "") or ""
        if tname:
            decl = self.types.decls.get(tname)
            tref = _g(decl, "type") if decl is not None else None
            if tref is not None and _g(tref, "kind") == "array":
                idx = _g(tref, "index")
                if idx is not None and _g(idx, "kind") == "subrange":
                    lo = self._const_int_expr(_g(idx, "low"))
                    if lo is not None:
                        start_code = f"v_int({lo})"
        if start_code is None:
            start_code = self._array_start_code(start)
        val = _g(expr, "value")
        val_code = self.compile_expr(val) if val is not None else "v_void()"
        hint = self.elem_hint(self.infer_type(val)) if val is not None else ""
        mode = _g(expr, "mode", "range")
        if mode == "len":
            length = _g(expr, "length")
            length_code = self.compile_expr(length) if length is not None else "v_int(0)"
            return f"array_gen_len({start_code}, {length_code}, {val_code}, {names.rs_str(hint)})?"
        stop = _g(expr, "stop")
        stop_code = self.compile_expr(stop) if stop is not None else "v_int(0)"
        return f"array_gen_range({start_code}, {stop_code}, {val_code}, {names.rs_str(hint)})?"

    def _compile_set_lit(self, expr: Any) -> str:
        elems = list(_g(expr, "elements", []) or [])
        # Range elements are flattened into the set; nested set literals
        # (e.g. case-when values like {{1}}) stay single elements.
        flags = ", ".join("true" if _cls(e) == "RangeExpr" else "false" for e in elems)
        if len(elems) <= 8:
            codes = ", ".join(self.compile_expr(e) for e in elems)
            vec = "Vec::new()" if not elems else f"vec![{codes}]"
            fvec = f"vec![{flags}]" if elems else "Vec::new()"
            return f"make_set_flags({vec}, {fvec})?"
        lines = [f"let mut rs7_set_elems: Vec<Value> = Vec::with_capacity({len(elems)});"]
        for e in elems:
            lines.append(f"rs7_set_elems.push({self.compile_expr(e)});")
        lines.append(f"make_set_flags(rs7_set_elems, vec![{flags}])?")
        return _block(lines)

    # ------------------------------------------------------------ calls
    def _arity_fits(self, fi: FuncInfo, nargs: int) -> bool:
        params = fi.params
        if nargs > len(params):
            return False
        for j in range(nargs, len(params)):
            if _g(params[j], "default", None) is None:
                return False
        return True

    def _select_call(self, name: str, args: list[Any], want_value: bool):
        all_f = self.funcs_by_name.get(name, [])
        viable = []
        for fi in all_f:
            if want_value and fi.is_proc:
                continue
            if not self._arity_fits(fi, len(args)):
                continue
            compats = []
            exact = 0
            ok = True
            for i in range(len(args)):
                p = fi.params[i]
                if _g(p, "mode", "") in ("attr", "marker"):
                    # Type/symbol marker parameter: the argument is a type
                    # name (or marker), not a value of the parameter type.
                    # Require the type name to match for overload selection.
                    if _cls(args[i]) == "Name":
                        pty = self.resolve_tr(_g(p, "type"))
                        anm = _g(args[i], "name", "")
                        if anm != pty.canon and anm != _g(p, "name", ""):
                            ok = False
                            break
                        exact += 2
                    compats.append("yes")
                    continue
                aty = self.infer_type(args[i])
                pty = self.resolve_tr(_g(p, "type"))
                c = self.types.compat(aty, pty)
                if c == "no":
                    ok = False
                    break
                compats.append(c)
                if aty.canon == pty.canon:
                    exact += 1
            if ok:
                all_yes = all(c == "yes" for c in compats)
                viable.append((fi, all_yes, exact, compats))
        viable.sort(key=lambda t: (-t[2], t[0].index))
        return viable

    _RAISES_INTRINSICS = {
        "raisesRangeError": "RANGE_ERROR", "raisesIndexError": "INDEX_ERROR",
        "raisesFileError": "FILE_ERROR", "raisesNumericError": "NUMERIC_ERROR",
        "raisesIllegalAction": "ILLEGAL_ACTION", "raisesOverflowError2": "OVERFLOW_ERROR",
    }

    def _thunk_call_code(self, name: str):
        vi = self.lookup(name)
        if vi is not None and vi.mode == "thunk":
            return f"{vi.cell}(vm, g)?"
        return None

    def _named_func_thunk_closure(self, arg, node):
        # A Name referring to a 0-parameter proc/func passed as a thunk:
        # build a closure that calls it.
        if _cls(arg) != "Name":
            return None
        nm = _g(arg, "name", "")
        if self.lookup(nm) is not None:
            return None
        cands = [fi for fi in self.funcs_by_name.get(nm, [])
                 if self._arity_fits(fi, 0)]
        if not cands:
            return None
        fi = cands[0]
        if fi.is_proc:
            call = self._emit_direct_user_call_stmt(fi, [], node)
            return ("&(|vm: &mut Vm, g: &mut Globals| -> RtResult<Value> { "
                    + call + " Ok(v_void()) })")
        body = self._compile_call_value(nm, [], node)
        return "&(|vm: &mut Vm, g: &mut Globals| -> RtResult<Value> { Ok(" + body + ") })"

    def _json_desc_for_tr(self, tr: Any) -> str:
        if tr is None:
            return "?"
        kind = _g(tr, "kind", "named")
        if kind == "array":
            return "array " + self._json_desc_for_tr(_g(tr, "elem"))
        if kind == "hash":
            return ("hash [" + self._json_desc_for_tr(_g(tr, "key")) + "] "
                    + self._json_desc_for_tr(_g(tr, "elem")))
        if kind == "set":
            return "set of " + self._json_desc_for_tr(_g(tr, "elem"))
        if kind == "subrange":
            return "integer"
        if kind == "named":
            return self._json_desc_for_name(str(_g(tr, "name", "") or ""))
        return str(_g(tr, "raw", "") or kind)

    def _json_desc_for_ty(self, ty: Any) -> str:
        kind = _g(ty, "kind", "")
        if kind == "array":
            return "array " + self._json_desc_for_ty(_g(ty, "elem"))
        if kind == "hash":
            return ("hash [" + self._json_desc_for_ty(_g(ty, "key")) + "] "
                    + self._json_desc_for_ty(_g(ty, "elem")))
        if kind == "set":
            return "set of " + self._json_desc_for_ty(_g(ty, "elem"))
        return self._json_desc_for_name(str(_g(ty, "name", "") or _g(ty, "canon", "") or ""))

    def _json_desc_for_name(self, name: str) -> str:
        if not name:
            return "?"
        if name in ("rational", "bigRational", "complex"):
            return name
        ty = self.resolve_type_string(name)
        if ty is not None and _g(ty, "kind", "") in ("array", "hash", "set"):
            return self._json_desc_for_ty(ty)
        if name in self.types.enums:
            return "enum:" + name
        if name in self.types.structs:
            fields = self.types.structs.get(name, []) or []
            inner = ",".join(
                str(_g(f, "name", "")) + ":" + self._json_desc_for_tr(_g(f, "type"))
                for f in fields)
            return "struct:" + name + "(" + inner + ")"
        decl = self.types.decls.get(name)
        if decl is not None:
            tr = _g(decl, "type")
            if tr is not None:
                return self._json_desc_for_tr(tr)
        return name

    def _emit_json_builtin(self, name: str, args: list[Any], type_index: int, desc: str) -> str:
        bind: list[str] = []
        arg_codes: list[str] = []
        for i, a in enumerate(args):
            if i == type_index:
                arg_codes.append(f"Arg::Val(Value::Str({names.rs_str(desc)}.to_string()))")
            elif self.is_addressable(a):
                bind.append(f"let rs7_b{i}: Cell = {self.compile_cell(a)};")
                arg_codes.append(f"Arg::Cell(rs7_b{i})")
            else:
                bind.append(f"let rs7_b{i}: Value = {self.compile_expr(a)};")
                arg_codes.append(f"Arg::Val(rs7_b{i})")
        vec = "vec![" + ", ".join(arg_codes) + "]"
        tail = f"call_builtin(vm, {names.rs_str(name)}, {vec})?"
        return _block(bind + [tail])

    def _compile_call_value(self, name: str, args: list[Any], node: Any) -> str:
        if name == "float" and len(args) == 1 and self.infer_type(args[0]).canon == "bin16":
            ac = self.compile_expr(args[0])
            return ('({ let rs7_av: Value = ' + ac +
                    '; call_builtin(vm, "float16b", vec![Arg::Val(rs7_av)])? })')
        if name == "arrExpr" and len(args) == 1:
            # DECLARE_ARR_EXPR template helper: identity with deep copy.
            ac = self.compile_expr(args[0])
            return ("({ let rs7_av: Value = " + ac + "; deep_clone(&rs7_av) })")
        if name in self._RAISES_INTRINSICS and len(args) == 1:
            ac = self.compile_expr(args[0])
            exc = self._RAISES_INTRINSICS[name]
            return ('(|| -> RtResult<Value> { let rs7_try: RtResult<Value> = '
                    '(|| -> RtResult<Value> { Ok(' + ac + ') })(); match rs7_try { '
                    'Ok(_) => Ok(v_bool(false)), '
                    'Err(Signal::Exn(ref e)) if e == ' + names.rs_str(exc) + ' => Ok(v_bool(true)), '
                    'Err(rs7_e) => Err(rs7_e) } })()?')
        if name == "parseStri" and args and not self.funcs_by_name.get(name):
            is_bstring = self.infer_type(args[0]).canon == "bstring"
            return self._emit_builtin_value(
                "parseStriBString" if is_bstring else "parseStri", args)
        if name in ("fromJson", "parseJson") and not self.funcs_by_name.get(name):
            tindex = 1 if name == "fromJson" else 2
            if len(args) > tindex and _cls(args[tindex]) == "Name":
                tname = _g(args[tindex], "name", "")
                if self.is_type_name(tname) and self.lookup(tname) is None:
                    return self._emit_json_builtin(
                        name, args, tindex, self._json_desc_for_name(tname))
        if name == "elements" and len(args) == 1 and not self.funcs_by_name.get(name):
            if _cls(args[0]) == "Name":
                tname = _g(args[0], "name", "")
                if tname in self.types.structs and self.lookup(tname) is None:
                    elems = []
                    for f in self.types.structs.get(tname, []) or []:
                        fty = self.resolve_tr(_g(f, "type"))
                        elems.append(
                            f"make_struct_element({names.rs_str(_g(f, 'name', ''))}, "
                            f"{names.rs_str(fty.canon)})")
                    vec = "vec![" + ", ".join(elems) + "]"
                    return f"new_array_val(1, {vec}, {names.rs_str('structElement')})"
        _tc = self._thunk_call_code(name)
        if _tc is not None:
            return _tc
        viable = self._select_call(name, args, True)
        if viable:
            yes = [v for v in viable if v[1]]
            if len(viable) == 1 and viable[0][1]:
                return self._emit_direct_user_call_value(viable[0][0], args, node)
            if len(yes) == 1:
                return self._emit_direct_user_call_value(yes[0][0], args, node)
            fis = [v[0] for v in viable]
            return self._emit_dispatch_value("call", name, fis, args, node)
        return self._emit_builtin_value(name, args)

    def _compile_call_stmt(self, name: str, args: list[Any], node: Any) -> str:
        _tc = self._thunk_call_code(name)
        if _tc is not None:
            return _tc
        viable = self._select_call(name, args, False)
        if viable:
            yes = [v for v in viable if v[1]]
            if len(viable) == 1 and viable[0][1]:
                return self._emit_direct_user_call_stmt(viable[0][0], args, node)
            if len(yes) == 1:
                return self._emit_direct_user_call_stmt(yes[0][0], args, node)
            fis = [v[0] for v in viable]
            return self._emit_dispatch_stmt("call", name, fis, args, node)
        return self._emit_builtin_stmt(name, args)

    @staticmethod
    def _mode_of(p: Any) -> str:
        return _g(p, "mode", "in") or "in"

    @staticmethod
    def _is_thunk_type(tr: Any) -> bool:
        if tr is None:
            return False
        if _g(tr, "kind", "named") != "named":
            return False
        return _g(tr, "name", "") in ("func", "varfunc", "proc")

    def _thunk_ret_ty(self, tr: Any) -> Ty:
        elem = _g(tr, "elem", None)
        if elem is not None:
            return self.resolve_tr(elem)
        return Ty("unknown", "?")

    @staticmethod
    def _value_param_expr(mode: str, val_code: str) -> str:
        if mode in ("in var", "val"):
            return f"cell_new({val_code})"
        return f"cell_ro({val_code})"

    def _emit_direct_user_call(self, fi: FuncInfo, args: list[Any], node: Any) -> tuple[str, list[str]]:
        lines: list[str] = []
        param_exprs: list[str] = []
        nargs = len(args)
        for j, p in enumerate(fi.params):
            mode = self._mode_of(p)
            if j < nargs:
                arg = args[j]
            else:
                arg = _g(p, "default", None)
                if arg is None and self.strict:
                    self.fail(node, f"missing argument {j + 1} in call to '{fi.name}'")
            if self._is_thunk_type(_g(p, "type")):
                if arg is not None and _cls(arg) == "Name":
                    vi = self.lookup(_g(arg, "name", ""))
                    if vi is not None and vi.mode == "thunk":
                        param_exprs.append(vi.cell)
                        continue
                    named_closure = self._named_func_thunk_closure(arg, node)
                    if named_closure is not None:
                        param_exprs.append(named_closure)
                        continue
                body = self.compile_expr(arg) if arg is not None else "v_void()"
                cvar = f"rs7_fn{j}"
                lines.append(f"let {cvar} = |vm: &mut Vm, g: &mut Globals| -> RtResult<Value> {{ Ok({body}) }};")
                param_exprs.append(f"&{cvar}")
                continue
            if mode in ("inout", "out", "ref"):
                if j < nargs and arg is not None and self.is_addressable(arg):
                    cvar = f"rs7_p{j}"
                    lines.append(f"let {cvar}: Cell = {self.compile_cell(arg)};")
                    param_exprs.append(f"{cvar}.clone()")
                elif mode == "out":
                    cvar = f"rs7_p{j}"
                    lines.append(f"let {cvar}: Cell = cell_empty();")
                    param_exprs.append(f"{cvar}.clone()")
                elif mode == "ref" and j < nargs and arg is not None:
                    cvar = f"rs7_p{j}"
                    lines.append(f"let {cvar}: Cell = cell_ro({self.compile_expr(arg)});")
                    param_exprs.append(f"{cvar}.clone()")
                else:
                    if self.strict and j < nargs:
                        self.fail(arg if arg is not None else node,
                                  f"argument {j + 1} of '{fi.name}' must be an lvalue for '{mode}' parameter")
                    cvar = f"rs7_p{j}"
                    lines.append(f"let {cvar}: Cell = cell_empty();")
                    param_exprs.append(f"{cvar}.clone()")
            else:
                vvar = f"rs7_a{j}"
                code = self.compile_expr(arg) if arg is not None else "v_void()"
                lines.append(f"let {vvar}: Value = {code};")
                param_exprs.append(self._value_param_expr(mode, vvar))
        for (synth, orig, _tref) in fi.captures:
            param_exprs.append(self._capture_arg_code(orig, synth))
        fname = names.func_name(fi.name, fi.index)
        call_args = "vm, g" + (", " + ", ".join(param_exprs) if param_exprs else "")
        return f"{fname}({call_args})", lines

    def _emit_direct_user_call_value(self, fi: FuncInfo, args: list[Any], node: Any) -> str:
        call, lines = self._emit_direct_user_call(fi, args, node)
        if not lines:
            return f"{call}?"
        return _block(lines + [f"{call}?"])

    def _emit_direct_user_call_stmt(self, fi: FuncInfo, args: list[Any], node: Any) -> str:
        call, lines = self._emit_direct_user_call(fi, args, node)
        if not lines:
            return f"{call}?;"
        return _block(lines + [f"{call}?;"])

    def _compile_user_dispatch_args(self, args: list[Any], fis: list[FuncInfo] | None = None) -> tuple[list[str], list[str]]:
        lines: list[str] = []
        prefixes: list[str] = []
        for i, arg in enumerate(args):
            # Call-by-name (thunk) arguments must not be evaluated eagerly before dispatch.
            if fis is not None:
                relevant = [fi for fi in fis if i < len(fi.params)]
                if relevant and all(self._is_thunk_type(_g(fi.params[i], "type")) for fi in relevant):
                    prefixes.append("t")
                    continue
            if self.is_addressable(arg):
                lines.append(f"let rs7_c{i}: Cell = {self.compile_cell(arg)};")
                lines.append(f"let rs7_a{i}: Value = read(&rs7_c{i});")
                prefixes.append("c")
            else:
                lines.append(f"let rs7_a{i}: Value = {self.compile_expr(arg)};")
                prefixes.append("v")
        return prefixes, lines

    def _branch_param_exprs(self, fi: FuncInfo, args: list[Any], prefixes: list[str],
                            node: Any) -> list[str]:
        out: list[str] = []
        nargs = len(args)
        for j, p in enumerate(fi.params):
            mode = self._mode_of(p)
            if self._is_thunk_type(_g(p, "type")):
                arg = args[j] if j < nargs else _g(p, "default", None)
                if arg is not None and _cls(arg) == "Name":
                    vi = self.lookup(_g(arg, "name", ""))
                    if vi is not None and vi.mode == "thunk":
                        out.append(vi.cell)
                        continue
                    named_closure = self._named_func_thunk_closure(arg, node)
                    if named_closure is not None:
                        out.append(named_closure)
                        continue
                body = self.compile_expr(arg) if arg is not None else "v_void()"
                out.append("&(|vm: &mut Vm, g: &mut Globals| -> RtResult<Value> { Ok(" + body + ") })")
                continue
            if j < nargs:
                is_addr = prefixes[j] == "c"
                if mode in ("inout", "out", "ref"):
                    if is_addr:
                        out.append(f"rs7_c{j}.clone()")
                    elif mode == "out":
                        out.append("cell_empty()")
                    elif mode == "ref":
                        # Read-only reference: wrap the evaluated value
                        # (mirrors the direct-call path).
                        out.append(f"cell_ro(rs7_a{j}.clone())")
                    else:
                        if self.strict:
                            self.fail(args[j], f"argument {j + 1} of '{fi.name}' must be an lvalue for '{mode}' parameter")
                        out.append("cell_empty()")
                else:
                    pty = self.resolve_tr(_g(p, "type"))
                    aval = f"rs7_a{j}.clone()"
                    if pty.canon == "integer":
                        aval = f"bigint_to_int_value({aval})?"
                    if mode in ("in var", "val"):
                        out.append(f"cell_new({aval})")
                    else:
                        out.append(f"cell_ro({aval})")
            else:
                default = _g(p, "default", None)
                if default is None:
                    if self.strict:
                        self.fail(node, f"missing argument {j + 1} in call to '{fi.name}'")
                    out.append("cell_empty()" if mode in ("inout", "out", "ref") else "cell_ro(v_void())")
                    continue
                if mode in ("inout", "out", "ref"):
                    if mode == "out":
                        out.append("cell_empty()")
                    else:
                        if self.strict:
                            self.fail(default, f"default argument for '{mode}' parameter of '{fi.name}' is not an lvalue")
                        out.append("cell_empty()")
                else:
                    dcode = self.compile_expr(default)
                    if mode in ("in var", "val"):
                        out.append(f"cell_new({dcode})")
                    else:
                        out.append(f"cell_ro({dcode})")
        for (synth, orig, _tref) in getattr(fi, "captures", []):
            out.append(self._capture_arg_code(orig, synth))
        return out

    def _match_name(self, pty: Ty) -> str:
        if pty.kind == "array":
            elem = pty.elem.canon if pty.elem is not None else ""
            return ("array " + elem).strip() if elem and elem != "?" else "array"
        return pty.canon

    def _branch_cond(self, fi: FuncInfo, nargs_provided: int, prefixes: list[str] | None = None) -> str:
        conds: list[str] = []
        for j in range(min(nargs_provided, len(fi.params))):
            if prefixes is not None and j < len(prefixes) and prefixes[j] == "t":
                continue
            p = fi.params[j]
            pty = self.resolve_tr(_g(p, "type"))
            if _g(p, "mode", "") == "marker":
                mname = _g(p, "name", "")
                alts = [f"rs7_enum_is(&rs7_a{j}, \"action\", {self._action_ord(mname)})"]
                ev = self.types.enum_values.get(mname)
                if ev is not None:
                    alts.append(f"rs7_enum_is(&rs7_a{j}, {names.rs_str(ev[0])}, {ev[1]})")
                marker_ord = getattr(self, "_marker_ord", None)
                if marker_ord is None:
                    marker_ord = {}
                    for _fis in self.funcs_by_name.values():
                        for _fi in _fis:
                            for _pp in _fi.params:
                                if _g(_pp, "mode", "") == "marker":
                                    marker_ord.setdefault(_g(_pp, "name", ""), len(marker_ord))
                    self._marker_ord = marker_ord
                if mname in marker_ord:
                    alts.append(f"rs7_enum_is(&rs7_a{j}, \"symbol\", {marker_ord[mname]})")
                if pty.kind != "unknown" and not pty.wildcard:
                    alts.append(f"rs7_matches(&rs7_a{j}, {names.rs_str(self._match_name(pty))})")
                conds.append("(" + " || ".join(alts) + ")")
                continue
            if pty.kind == "unknown" or pty.wildcard:
                continue
            if pty.kind == "struct":
                # Accept values of descendant (sub) structs as well.
                alts = [pty.name]
                for sname in self.types.structs:
                    seen: set[str] = set()
                    cur = sname
                    while cur is not None and cur not in seen:
                        if cur == pty.name:
                            alts.append(sname)
                            break
                        seen.add(cur)
                        cur = self.types.struct_parent.get(cur)
                cond = " || ".join(
                    f"rs7_matches(&rs7_a{j}, {names.rs_str(a)})" for a in alts)
                conds.append(f"({cond})")
                continue
            conds.append(f"rs7_matches(&rs7_a{j}, {names.rs_str(self._match_name(pty))})")
        if not conds:
            return "true"
        return " && ".join(conds)

    def _fallback_builtin_args(self, nargs: int, prefixes: list[str]) -> str:
        if nargs == 0:
            return "Vec::new()"
        items = []
        for i in range(nargs):
            if prefixes[i] == "c":
                items.append(f"Arg::Cell(rs7_c{i}.clone())")
            elif prefixes[i] == "t":
                # Unevaluated thunk argument: fallback builtin receives a placeholder.
                items.append("Arg::Val(v_void())")
            else:
                items.append(f"Arg::Val(rs7_a{i}.clone())")
        return "vec![" + ", ".join(items) + "]"

    def _emit_dispatch_value(self, kind: str, name_or_op: str, fis: list[FuncInfo],
                             args: list[Any], node: Any, unary: bool = False) -> str:
        prefixes, bind_lines = self._compile_user_dispatch_args(args, fis)
        branches: list[str] = []
        for bi, fi in enumerate(fis):
            params = self._branch_param_exprs(fi, args, prefixes, node)
            fname = names.func_name(fi.name, fi.index)
            call_args = "vm, g" + (", " + ", ".join(params) if params else "")
            call = f"{fname}({call_args})"
            cond = self._branch_cond(fi, len(args), prefixes)
            head = "if" if bi == 0 else " else if"
            branches.append(f"{head} {cond} {{\n    {call}?\n}}")
        if kind == "call":
            fb = f"call_builtin(vm, {names.rs_str(name_or_op)}, {self._fallback_builtin_args(len(args), prefixes)})?"
        elif unary:
            fb = f"op_un({names.rs_str(name_or_op)}, rs7_a0.clone())?"
        else:
            fb = f"op_bin({names.rs_str(name_or_op)}, rs7_a0.clone(), rs7_a1.clone())?"
        body = "\n".join(bind_lines)
        if branches:
            if body:
                body += "\n"
            body += "".join(branches) + f" else {{\n    {fb}\n}}"
        else:
            body = "\n".join(bind_lines + [fb])
        return "{\n" + _indent(body, 4) + "\n}"

    def _emit_dispatch_stmt(self, kind: str, name: str, fis: list[FuncInfo],
                            args: list[Any], node: Any) -> str:
        prefixes, bind_lines = self._compile_user_dispatch_args(args, fis)
        branches: list[str] = []
        for bi, fi in enumerate(fis):
            params = self._branch_param_exprs(fi, args, prefixes, node)
            fname = names.func_name(fi.name, fi.index)
            call_args = "vm, g" + (", " + ", ".join(params) if params else "")
            call = f"{fname}({call_args})?;"
            cond = self._branch_cond(fi, len(args), prefixes)
            head = "if" if bi == 0 else " else if"
            branches.append(f"{head} {cond} {{\n    {call}\n}}")
        fb = f"call_builtin(vm, {names.rs_str(name)}, {self._fallback_builtin_args(len(args), prefixes)})?;"
        body = "\n".join(bind_lines)
        if branches:
            if body:
                body += "\n"
            body += "".join(branches) + f" else {{\n    {fb}\n}}"
        else:
            body = "\n".join(bind_lines + [fb])
        return "{\n" + _indent(body, 4) + "\n}"

    def _emit_builtin_value(self, name: str, args: list[Any]) -> str:
        if not args:
            return f"call_builtin(vm, {names.rs_str(name)}, Vec::new())?"
        bind: list[str] = []
        arg_codes: list[str] = []
        for i, a in enumerate(args):
            if self.is_addressable(a):
                bind.append(f"let rs7_b{i}: Cell = {self.compile_cell(a)};")
                arg_codes.append(f"Arg::Cell(rs7_b{i})")
            else:
                bind.append(f"let rs7_b{i}: Value = {self.compile_expr(a)};")
                arg_codes.append(f"Arg::Val(rs7_b{i})")
        vec = "vec![" + ", ".join(arg_codes) + "]"
        tail = f"call_builtin(vm, {names.rs_str(name)}, {vec})?"
        return _block(bind + [tail])

    def _emit_builtin_stmt(self, name: str, args: list[Any]) -> str:
        return self._emit_builtin_value(name, args) + ";"

    # ------------------------------------------------------------ constructors
    def gen_struct_default(self, sname: str) -> str:
        fields = list(self.types.all_fields(sname))
        self.reset_ctx("init")
        lines: list[str] = []
        entries: list[str] = []
        for f in fields:
            fname = _g(f, "name", "")
            fty = self.resolve_tr(_g(f, "type"))
            init = _g(f, "init")
            cell = names.local_name(fname)
            init_code = (self.compile_expr(init) if init is not None
                         else self.default_expr_for_tr(_g(f, "type")))
            lines.append(f"    let {cell}: Cell = cell_new({init_code});")
            self.add_var(VarInfo(fname, cell, fty, "field", const=bool(_g(f, "const", False))))
            entries.append(f"({names.rs_str(fname)}, {cell})")
        fn = names.default_fn_name(sname)
        body = "\n".join(lines)
        vec = "Vec::new()" if not entries else "vec![" + ", ".join(entries) + "]"
        return (
            f"fn {fn}(vm: &mut Vm, g: &mut Globals) -> RtResult<Value> {{\n"
            + (body + "\n" if body else "")
            + f"    Ok(make_struct({names.rs_str(sname)}, {vec}))\n"
            + "}"
        )

    @staticmethod
    def _skip_top_macro(st: Any) -> bool:
        if _cls(st) != "ExprStmt":
            return False
        ex = _g(st, "expr")
        if _cls(ex) != "Call":
            return False
        name = _g(ex, "name", "")
        if name.startswith("enable_") or name.startswith("declare_"):
            return True
        return name in ("type_implements_interface", "CASE_DECLS")

    def gen_globals_struct(self) -> str:
        if not self.globals:
            return "struct Globals {}"
        out = ["struct Globals {"]
        for gi in self.globals:
            out.append(f"    {gi.field}: Cell,")
        out.append("}")
        return "\n".join(out)

    def gen_init_globals(self) -> str:
        self.reset_ctx("init")
        struct_lines = ["    let mut rs7_g = Globals {"]
        for gi in self.globals:
            struct_lines.append(f"        {gi.field}: cell_empty(),")
        struct_lines.append("    };")
        init_lines = ["    {"]
        for ename in sorted(self.types.enums.keys()):
            vals = list(self.types.enums.get(ename, []) or [])
            vlist = ", ".join(names.rs_str(v) for v in vals)
            init_lines.append(f'        register_enum({names.rs_str(ename)}, &[{vlist}]);')
        init_lines.append("        let g = &mut rs7_g;")
        for gi in self.globals:
            if getattr(gi, "init_code", None) is not None:
                code = gi.init_code
            else:
                init = _g(gi.decl, "init")
                code = (self.compile_expr(init) if init is not None
                        else self.default_expr_for_tr(_g(gi.decl, "type")))
            init_lines.append(f"        let rs7_init: Value = {code};")
            init_lines.append(f"        set(&g.{gi.field}, rs7_init);")
        # JSON struct-element name mappings (mapStructElementName funcs).
        for fi in self.funcs_by_name.get("mapStructElementName", []) or []:
            if fi.captures or len(fi.params) != 2:
                continue
            first = fi.params[0]
            if _g(first, "mode", "") != "attr":
                continue
            stype = self.resolve_tr(_g(first, "type")).canon
            if stype not in self.types.structs:
                continue
            fname = names.func_name(fi.name, fi.index)
            for f in self.types.structs.get(stype, []) or []:
                field_name = _g(f, "name", "")
                init_lines.append(
                    f"        register_json_name_map({names.rs_str(stype)}, "
                    f"{names.rs_str(field_name)}, &{fname}(vm, g, "
                    f"cell_ro(make_type_value({names.rs_str(stype)})), "
                    f"cell_ro(Value::Str({names.rs_str(field_name)}.to_string())))?);")
        if self.top_stmts:
            self.reset_ctx("init")
            for st in self.top_stmts:
                if self._skip_top_macro(st):
                    continue
                code = self.compile_stmt(st, 8).rstrip("\n")
                if code:
                    init_lines.append(code)
        init_lines.append("    }")
        init_lines.append("    Ok(rs7_g)")
        return (
            "fn init_globals(vm: &mut Vm) -> RtResult<Globals> {\n"
            + "\n".join(struct_lines) + "\n"
            + "\n".join(init_lines) + "\n"
            + "}"
        )

    # ------------------------------------------------------------ functions
    def gen_function(self, fi: FuncInfo) -> str:
        decl = fi.decl
        is_proc = fi.is_proc
        self.reset_ctx("proc" if is_proc else "func")
        sig_params: list[str] = []
        param_infos: list[VarInfo] = []
        for p in fi.params:
            pname = _g(p, "name", "")
            aname = names.arg_name(pname)
            ptr = _g(p, "type")
            if self._is_thunk_type(ptr):
                sig_params.append(f"{aname}: &dyn Fn(&mut Vm, &mut Globals) -> RtResult<Value>")
                pty = self._thunk_ret_ty(ptr)
                param_infos.append(VarInfo(pname, aname, pty, "thunk"))
            else:
                sig_params.append(f"{aname}: Cell")
                pty = self.resolve_tr(ptr)
                mode = self._mode_of(p)
                param_infos.append(VarInfo(pname, aname, pty, mode, const=(mode == "in")))
        for (synth, _orig, tref) in fi.captures:
            aname = names.arg_name(synth)
            sig_params.append(f"{aname}: Cell")
            param_infos.append(VarInfo(synth, aname, self.resolve_tr(tref), "inout"))
        lines: list[str] = []
        for vi in param_infos:
            self.add_var(vi)
        ret_ty: Ty = Ty("unknown", "?")
        if not is_proc:
            ret_ty = self.resolve_tr(_g(decl, "ret_type"))
            self.ret_ty = ret_ty
            rname = _g(decl, "result_name", None)
            if rname is not None and rname != "__result":
                rtr = (_g(decl, "result_type") if _g(decl, "result_type") is not None
                       else _g(decl, "ret_type"))
                rty = self.resolve_tr(rtr)
                rinit = _g(decl, "result_init", None)
                rcell = names.local_name(rname)
                init_code = self.compile_expr(rinit) if rinit is not None else self.default_expr_for_tr(rtr)
                lines.append(f"    let {rcell}: Cell = cell_new({init_code});")
                self.result_cell = rcell
                self.add_var(VarInfo(rname, rcell, rty, "result"))
            else:
                self.result_cell = None
        else:
            self.ret_ty = Ty("unknown", "?")
            self.result_cell = None
        # DYNAMIC interface declarations dispatch at runtime to the
        # implementing function of the same name/arity: struct-typed
        # first parameters match on the runtime struct type, and
        # enum-literal marker parameters (e.g. PATTERN(SQUARE_BLOCK,
        # ROT_1)) match on the enum ordinal.
        if _g(decl, "dynamic", False) and param_infos and param_infos[0].mode != "thunk":
            for cand in self.funcs_by_name.get(fi.name, []):
                if cand is fi or _g(cand.decl, "dynamic", False):
                    continue
                if len(cand.params) != len(fi.params) or not cand.params:
                    continue
                conds: list[str] = []
                usable = True
                for j, cp in enumerate(cand.params):
                    if _g(cp, "mode", "") == "marker":
                        ev = self.types.enum_values.get(_g(cp, "name", ""))
                        if ev is None:
                            usable = False
                            break
                        conds.append(
                            f"rs7_enum_is(&read(&{param_infos[j].cell}), "
                            f"{names.rs_str(ev[0])}, {ev[1]})")
                    elif j == 0:
                        pty = self.resolve_tr(_g(cp, "type"))
                        if pty.kind == "struct":
                            conds.append(
                                f"rs7_matches(&read(&{param_infos[j].cell}), "
                                f"{names.rs_str(pty.name)})")
                        elif pty.kind == "enum":
                            conds.append(
                                f"rs7_matches(&read(&{param_infos[j].cell}), "
                                f"{names.rs_str(pty.name)})")
                if not usable or not conds:
                    continue
                cname = names.func_name(cand.name, cand.index)
                call_args = ", ".join(
                    ["vm", "g"] + [vi.cell + ".clone()" for vi in param_infos])
                lines.append(f"    if {' && '.join(conds)} {{")
                lines.append(f"        return {cname}({call_args});")
                lines.append("    }")
        action_name = _g(decl, "action", "") or ""
        if action_name == "BST_APPEND" and len(fi.params) >= 2:
            dest_vi = self.lookup(_g(fi.params[0], "name", ""))
            ext_vi = self.lookup(_g(fi.params[1], "name", ""))
            if dest_vi is not None and ext_vi is not None:
                lines.append(
                    f"    assign_op(&({dest_vi.cell}), \"&:=\", read(&{ext_vi.cell}))?;")
        if action_name == "CMD_CONFIG_VALUE" and len(fi.params) == 1:
            # s7c's compile-time configuration lookup (cc_conf.s7i):
            # served by the runtime builtin table.
            p_vi = self.lookup(_g(fi.params[0], "name", ""))
            if p_vi is not None:
                lines.append(
                    f"    return call_builtin(vm, \"configValue\", "
                    f"vec![Arg::Cell({p_vi.cell}.clone())]);")
        local_cells: list[str] = []
        for loc in _g(decl, "locals", []) or []:
            if _g(loc, "is_forward", False):
                continue
            lname = _g(loc, "name", "")
            lty = self.resolve_tr(_g(loc, "type"))
            lcell = names.local_name(lname)
            linit = _g(loc, "init", None)
            init_code = (self.compile_expr(linit) if linit is not None
                         else self.default_expr_for_tr(_g(loc, "type")))
            lines.append(f"    let {lcell}: Cell = cell_new({init_code});")
            local_cells.append(lcell)
            self.add_var(VarInfo(lname, lcell, lty, "local", const=bool(_g(loc, "const", False))))
        body_stmts = list(_g(decl, "body", []) or [])
        fname = names.func_name(fi.name, fi.index)
        # Large bodies are split into helper functions: rustc
        # typeck/borrowck cost grows superlinearly with function
        # body size, so chunking keeps huge programs (chkint)
        # compilable in reasonable time.
        has_thunk = any(vi.mode == "thunk" for vi in param_infos)
        chunk_mode = len(body_stmts) > 60 and not has_thunk
        helpers: list[str] = []
        if chunk_mode:
            self.in_chunk = True
            self.chunk_ret_cell = names.local_name("rs7_ret_flag")
            self.chunk_retval_cell = (
                None if is_proc or self.result_cell is not None
                else names.local_name("rs7_ret_val"))
            lines.append(f"    let {self.chunk_ret_cell}: Cell = cell_new(v_bool(false));")
            if self.chunk_retval_cell is not None:
                lines.append(
                    f"    let {self.chunk_retval_cell}: Cell = cell_new("
                    f"{self.default_expr_for_tr(_g(decl, 'ret_type'))});")
            chunks: list[list[str]] = []
            cur: list[str] = []
            cur_lines = 0
            for st in body_stmts:
                code = self.compile_stmt(st, 4).rstrip("\n")
                if not code:
                    continue
                nlines = code.count("\n") + 1
                if cur and cur_lines + nlines > 400:
                    chunks.append(cur)
                    cur = []
                    cur_lines = 0
                cur.append(code)
                cur_lines += nlines
            if cur:
                chunks.append(cur)
            self.in_chunk = False
            hsig = ["vm: &mut Vm", "g: &mut Globals"]
            hsig += [f"{vi.cell}: &Cell" for vi in param_infos]
            if self.result_cell is not None:
                hsig.append(f"{self.result_cell}: &Cell")
            hsig += [f"{c}: &Cell" for c in local_cells]
            hsig.append(f"{self.chunk_ret_cell}: &Cell")
            if self.chunk_retval_cell is not None:
                hsig.append(f"{self.chunk_retval_cell}: &Cell")
            hcall = ["vm", "g"]
            hcall += [f"&{vi.cell}" for vi in param_infos]
            if self.result_cell is not None:
                hcall.append(f"&{self.result_cell}")
            hcall += [f"&{c}" for c in local_cells]
            hcall.append(f"&{self.chunk_ret_cell}")
            if self.chunk_retval_cell is not None:
                hcall.append(f"&{self.chunk_retval_cell}")
            if is_proc:
                final_expr = "Ok(())"
            elif self.result_cell is not None:
                final_expr = f"Ok(read(&{self.result_cell}))"
            else:
                final_expr = f"Ok(read(&{self.chunk_retval_cell}))"
            for ci, chunk in enumerate(chunks):
                hname = f"{fname}_chunk{ci}"
                helpers.append(
                    f"fn {hname}({', '.join(hsig)}) -> RtResult<()> {{\n"
                    + "\n".join(chunk) + "\n"
                    + "    Ok(())\n}"
                )
                lines.append(f"    {hname}({', '.join(hcall)})?;")
                lines.append(
                    f"    if as_bool(&read(&{self.chunk_ret_cell}))? {{ return {final_expr}; }}")
            self.chunk_ret_cell = None
            self.chunk_retval_cell = None
        else:
            for st in body_stmts:
                code = self.compile_stmt(st, 4).rstrip("\n")
                if code:
                    lines.append(code)
        if is_proc:
            lines.append("    Ok(())")
        else:
            if self.result_cell is not None:
                lines.append(f"    Ok(read(&{self.result_cell}))")
            else:
                lines.append(f"    Ok({self.default_expr_for_tr(_g(decl, 'ret_type'))})")
        all_params = "vm: &mut Vm, g: &mut Globals"
        if sig_params:
            all_params += ", " + ", ".join(sig_params)
        ret = "()" if is_proc else "Value"
        main_text = (
            f"fn {fname}({all_params}) -> RtResult<{ret}> {{\n"
            + "\n".join(lines) + "\n"
            + "}"
        )
        return "\n\n".join(helpers + [main_text]) if helpers else main_text

    def gen_main(self) -> str:
        call = ""
        if self.main_func is not None:
            fname = names.func_name(self.main_func.name, self.main_func.index)
            if self.main_func.is_proc:
                call = f"        {fname}(&mut vm, &mut g)?;\n"
            else:
                call = f"        let _ = {fname}(&mut vm, &mut g)?;\n"
        return (
            "fn main() {\n"
            "    let mut vm = Vm::new();\n"
            "    vm.set_args(std::env::args().skip(1).collect());\n"
            "    let rs7_result: RtResult<()> = (|| -> RtResult<()> {\n"
            "        let mut g = init_globals(&mut vm)?;\n"
            + call +
            "        Ok(())\n"
            "    })();\n"
            "    match rs7_result {\n"
            "        Ok(()) => {}\n"
            "        Err(Signal::Exit(rs7_code)) => { let _ = std::io::Write::flush(&mut std::io::stdout()); std::process::exit(rs7_code) },\n"
            "        Err(Signal::Exn(rs7_name)) => {\n"
            "            let _ = std::io::Write::flush(&mut std::io::stdout());\n"
            '            eprintln!("*** Uncaught exception {}", rs7_name);\n'
            "            std::process::exit(1);\n"
            "        }\n"
            "    }\n"
            "}"
        )

    # ------------------------------------------------------------ entry
    def generate(self) -> str:
        mark = "use rs7_runtime::*;\n"
        header = f"// Generated by rs7c backend from {self.source_name.replace(chr(10), ' ')}\n"
        prelude = PRELUDE.replace(mark, mark + header, 1) if mark in PRELUDE else PRELUDE
        parts: list[str] = [prelude]
        for sname in self.struct_order:
            parts.append(self.gen_struct_default(sname))
        parts.append(self.gen_globals_struct())
        parts.append(self.gen_init_globals())
        for fi in self.funcs:
            parts.append(self.gen_function(fi))
        parts.append(self.gen_main())
        return "\n\n".join(parts) + "\n"


def generate_rust(program: Any, *, source_name: str = "program", strict: bool = True) -> str:
    old_limit = sys.getrecursionlimit()
    if old_limit < 50000:
        sys.setrecursionlimit(50000)
    try:
        return Codegen(program, source_name=source_name, strict=strict).generate()
    finally:
        sys.setrecursionlimit(old_limit)
