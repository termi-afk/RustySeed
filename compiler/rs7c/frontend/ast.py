"""AST node classes for the Seed7 frontend (see docs/AST_SPEC.md).

Every node accepts keyword ``line``/``col`` (1-based) for diagnostics.
"""
from __future__ import annotations

from dataclasses import dataclass, field as _field


@dataclass(kw_only=True)
class Node:
    line: int = 0
    col: int = 0


class Expr(Node):
    pass


class Stmt(Node):
    pass


# ---------------------------------------------------------------- types

@dataclass
class TypeRef(Node):
    kind: str = "named"          # named | array | hash | set | subrange | struct | unknown
    name: str = ""
    elem: "TypeRef | None" = None
    key: "TypeRef | None" = None
    index: "TypeRef | None" = None   # None => integer index starting at 1
    fields: "list[VarDecl]" = _field(default_factory=list)  # inline `new struct` fields (VarDecl)
    low: "Expr | None" = None
    high: "Expr | None" = None
    raw: str = ""


# ---------------------------------------------------------------- declarations

@dataclass
class Param(Node):
    name: str
    mode: str                    # in | inout | out | ref | val | "in var" | attr
    type: TypeRef
    default: "Expr | None" = None


@dataclass
class VarDecl(Node):
    name: str
    type: TypeRef
    init: "Expr | None" = None
    const: bool = False
    is_default: bool = False
    is_forward: bool = False


@dataclass
class TypeDecl(Node):
    name: str
    type: TypeRef
    struct_fields: "list[VarDecl] | None" = None
    is_new_struct: bool = False
    enum_values: "list[str] | None" = None


@dataclass
class FuncDecl(Node):
    name: str
    is_proc: bool
    ret_type: "TypeRef | None"
    params: "list[Param]"
    result_name: "str | None" = None
    result_type: "TypeRef | None" = None
    result_init: "Expr | None" = None
    locals: "list[VarDecl]" = _field(default_factory=list)
    body: "list[Stmt]" = _field(default_factory=list)
    forward: bool = False
    dynamic: bool = False
    action: str = ""
    is_operator: bool = False
    operator: "str | None" = None
    nested: list = _field(default_factory=list)


@dataclass
class Program(Node):
    source_path: str = ""
    items: list = _field(default_factory=list)
    includes: "list[str]" = _field(default_factory=list)
    included_files: "list[str]" = _field(default_factory=list)
    stdlib_includes: "list[str]" = _field(default_factory=list)


# ---------------------------------------------------------------- statements

@dataclass
class AssignStmt(Stmt):
    target: Expr
    op: str
    value: Expr


@dataclass
class AtAssignStmt(Stmt):
    target: Expr
    index: Expr
    value: Expr


@dataclass
class IfStmt(Stmt):
    branches: "list[tuple[Expr, list[Stmt]]]"
    else_body: "list[Stmt] | None" = None


@dataclass
class WhileStmt(Stmt):
    cond: Expr
    body: "list[Stmt]"


@dataclass
class RepeatStmt(Stmt):
    body: "list[Stmt]"
    cond: Expr


@dataclass
class ForStmt(Stmt):
    body: "list[Stmt]"
    var: "str | None" = None
    key_var: "str | None" = None
    container: bool = False
    expr: "Expr | None" = None
    start: "Expr | None" = None
    end: "Expr | None" = None
    direction: "str | None" = None
    step: "Expr | None" = None
    until: "Expr | None" = None


@dataclass
class CaseStmt(Stmt):
    expr: Expr
    whens: "list[tuple[Expr, list[Stmt]]]"
    otherwise: "list[Stmt] | None" = None


@dataclass
class BlockStmt(Stmt):
    body: "list[Stmt]"
    catches: "list[tuple[str, list[Stmt]]]" = _field(default_factory=list)
    otherwise: "list[Stmt] | None" = None


@dataclass
class ReturnStmt(Stmt):
    value: "Expr | None" = None


@dataclass
class RaiseStmt(Stmt):
    exception: Expr


@dataclass
class AssertStmt(Stmt):
    cond: Expr


@dataclass
class ExprStmt(Stmt):
    expr: Expr


@dataclass
class NoopStmt(Stmt):
    pass


# ---------------------------------------------------------------- expressions

@dataclass
class Literal(Expr):
    value: object
    kind: str                    # int | bigint | float | bool | char | string | null


@dataclass
class Name(Expr):
    name: str


@dataclass
class Unary(Expr):
    op: str
    expr: Expr


@dataclass
class Binary(Expr):
    op: str
    left: Expr
    right: Expr


@dataclass
class Ternary(Expr):
    cond: Expr
    then_expr: Expr
    else_expr: Expr


@dataclass
class Call(Expr):
    name: str
    args: "list[Expr]"


@dataclass
class Index(Expr):
    base: Expr
    index: Expr


@dataclass
class Slice(Expr):
    base: Expr
    kind: str                    # ".." | "len" | "fixLen"
    start: "Expr | None"
    end: "Expr | None"
    length: "Expr | None" = None


@dataclass
class Field(Expr):
    base: Expr
    name: str


@dataclass
class ArrayLit(Expr):
    elements: "list[Expr]"
    start: "Expr | None" = None
    type_name: str = ""


@dataclass
class HashEntry(Expr):
    key: "Expr"
    value: "Expr"


@dataclass
class GroupExpr(Expr):
    elements: "list[Expr]"


@dataclass
class ArrayGen(Expr):
    start: Expr
    stop: "Expr | None" = None
    length: "Expr | None" = None
    value: "Expr | None" = None
    mode: str = "range"
    type_name: str = ""


@dataclass
class SetLit(Expr):
    elements: "list[Expr]"


@dataclass
class RangeExpr(Expr):
    start: Expr
    end: Expr


__all__ = [
    "Node", "Expr", "Stmt", "TypeRef", "Param", "VarDecl", "TypeDecl", "FuncDecl",
    "Program", "AssignStmt", "AtAssignStmt", "IfStmt", "WhileStmt", "RepeatStmt",
    "ForStmt", "CaseStmt", "BlockStmt", "ReturnStmt", "RaiseStmt", "AssertStmt",
    "ExprStmt", "NoopStmt", "Literal", "Name", "Unary", "Binary", "Ternary", "Call",
    "Index", "Slice", "Field", "ArrayLit", "ArrayGen", "SetLit", "RangeExpr",
]
