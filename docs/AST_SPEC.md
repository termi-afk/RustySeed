# AST and frontend contract (`compiler/rs7c/frontend`)

Python 3.11+ (container has 3.13). No third-party dependencies in the frontend.
Public API exported from `compiler/rs7c/frontend/__init__.py`:

```python
from .ast import *            # all node classes below
from .parser import parse_source, parse_file, ParseError
```

## Entry points

```python
parse_source(source: str, *, path: str = "<string>",
             include_dirs: list[str] | None = None,
             resolve_includes: bool = False,
             stdlib_files: set[str] | None = None) -> Program
parse_file(path: str | os.PathLike, *, include_dirs: list[str] | None = None,
           stdlib_files: set[str] | None = None) -> Program
```

* `resolve_includes=True` / `parse_file`: `$ include "x.s7i";` and `include "x.s7i";`
  are resolved to files and their declarations are spliced into `Program.items` at the
  include position. Search order: directory of including file, each `-I` include dir,
  `stdlib_dir` (only for classification), then current working dir.
* Standard-library includes (anything whose basename is in `stdlib_files`, and by
  default every basename present in `references/seed7/lib` if that directory exists) are
  **not parsed**: they are recorded in `Program.includes` and skipped. Non-stdlib includes
  such as `test.s7i` and `environment.s7i` from `TheAlgorithms-Seed7/lib` are parsed; when
  one of their includes resolves to a stdlib file it is skipped. An include that cannot
  be found raises `ParseError` with the path and position.
* `resolve_includes=False`: include pragmas are recorded in `Program.includes` and no
  files are loaded (useful for parser unit tests).
* If `stdlib_files is None`, load basenames from `references/seed7/lib` (auto-detect
  relative to repo root); if not found, use a built-in set of common stdlib names.
* Include guards: the same resolved file is included at most once; cycles are broken.

`ParseError` has `.message`, `.path`, `.line`, `.column` and a readable `str()`.

## Nodes (dataclasses, all keyword-constructible)

Every expression and statement has `line: int = 0`, `col: int = 0`.

### Types

```python
@dataclass
class TypeRef:
    kind: str                    # "named" | "array" | "hash" | "set" | "subrange" | "struct" | "unknown"
    name: str = ""               # for named
    elem: TypeRef | None = None  # array element / hash value / set element
    key: TypeRef | None = None   # hash key
    index: TypeRef | None = None # array index type; None means integer
    fields: list[Field] = field(default_factory=list) # inline `new struct` if used
    low: Expr | None = None      # subrange
    high: Expr | None = None
    raw: str = ""                # normalized Seed7 spelling, e.g. "array integer"
```

In practice emit `kind="named"` for named types (builtin or user), `kind="array"` with
`elem` and optional `index` (named "integer" when omitted), `kind="hash"` with `key`/`elem`,
`kind="set"` with `elem`, `kind="subrange"` with `low`/`high`. `raw` must always contain a
normalized spelling.

### Declarations

```python
@dataclass
class Param:
    name: str
    mode: str                    # "in" | "inout" | "out" | "ref" | "val" | "in var" | "attr"
    type: TypeRef
    default: Expr | None = None

@dataclass
class VarDecl:                   # also top-level const/var and struct fields
    name: str
    type: TypeRef
    init: Expr | None = None
    const: bool = False
    is_default: bool = False     # `is default`
    is_forward: bool = False

@dataclass
class TypeDecl:
    name: str
    type: TypeRef
    struct_fields: list[VarDecl] | None = None
    is_new_struct: bool = False
    enum_values: list[str] | None = None

@dataclass
class FuncDecl:
    name: str
    is_proc: bool
    ret_type: TypeRef | None
    params: list[Param]
    result_name: str | None = None
    result_type: TypeRef | None = None
    result_init: Expr | None = None
    locals: list[VarDecl] = field(default_factory=list)
    body: list[Stmt] = field(default_factory=list)
    forward: bool = False
    dynamic: bool = False        # `is DYNAMIC`
    is_operator: bool = False
    operator: str | None = None
```

Normalisation rules for functions:

* `const func T: f(params) is func result var T: r is init; local ... begin ... end func;`
  -> `is_proc=False, ret_type=T, result_name=r, result_type=T, result_init=init, locals=[...], body=[...]`.
* `const func T: f(params) is return expr;` -> `result_name="__result"`, `result_type=T`,
  `result_init=None`, `body=[ReturnStmt(expr)]`.
* `const func T: f(params) is expr;` -> same normalisation with implicit `ReturnStmt(expr)`.
* `const func T: f(params) is func begin ... end func;` -> no result_name.
* A `result` block without `var T: name is init` -> `result_name="__result"`,
  `result_type=ret_type`, `result_init=None`.
* `proc` bodies are the same; `is_proc=True`, `ret_type=None`. `return;` has value None.
* `forward` -> `forward=True`, empty body/locals. Keep forward and definition both in
  `Program.items` (backend merges).
* Simple user-defined operator declarations like
  `const func color: (in color: col) * (in float: num) is func ... end func;`
  should parse as `FuncDecl(is_operator=True, operator="*", name="operator:*",
  params=[left,right])` if feasible. Attr/prefix forms not in the algorithm corpus; do not
  let them block the core corpus.

`Program`:

```python
@dataclass
class Program:
    source_path: str = ""
    items: list[VarDecl | TypeDecl | FuncDecl] = field(default_factory=list)  # source order
    includes: list[str] = field(default_factory=list)
    included_files: list[str] = field(default_factory=list)
    stdlib_includes: list[str] = field(default_factory=list)
```

Top-level forms: `const`/`var` declarations (VarDecl with const flag), `const func`/`const proc`
(FuncDecl; also tolerate `func`/`proc` without const), `const type` (TypeDecl), include
pragmas, and top-level `global ... end global` blocks if encountered (parse contents as
top-level items). Ignore `$ system ...;` pragmas. A top-level `const proc: main` must be in
`items`.

### Statements

```python
@dataclass
class AssignStmt:
    target: Expr
    op: str                      # ":=", "+:=", "-:=", "*:=", "/:=", "<<:=", ">>:=", "&:=", "><:=", "|:="
    value: Expr

@dataclass
class AtAssignStmt:              # target @:= [index] value
    target: Expr
    index: Expr
    value: Expr

@dataclass
class IfStmt:
    branches: list[tuple[Expr, list[Stmt]]]
    else_body: list[Stmt] | None = None

@dataclass
class WhileStmt:
    cond: Expr
    body: list[Stmt]

@dataclass
class RepeatStmt:
    body: list[Stmt]
    cond: Expr                   # exits when cond is TRUE (`until cond`)

@dataclass
class ForStmt:
    body: list[Stmt]
    var: str | None = None        # loop variable (None for `for key k range ...`)
    key_var: str | None = None    # second variable in `for x key k range ...`
    container: bool = False       # True: `for x range expr do`
    expr: Expr | None = None      # container expression when container=True
    start: Expr | None = None     # numeric range start (inclusive)
    end: Expr | None = None       # numeric range end (inclusive)
    direction: str | None = None  # "to" | "downto"
    step: Expr | None = None
    until: Expr | None = None     # optional `until` condition, checked before each iteration body

@dataclass
class CaseStmt:
    expr: Expr
    whens: list[tuple[Expr, list[Stmt]]]      # each when value is a set expression
    otherwise: list[Stmt] | None = None

@dataclass
class BlockStmt:
    body: list[Stmt]
    catches: list[tuple[str, list[Stmt]]] = field(default_factory=list)
    otherwise: list[Stmt] | None = None

@dataclass
class ReturnStmt:
    value: Expr | None = None

@dataclass
class RaiseStmt:
    exception: Expr               # usually Name("RANGE_ERROR")

@dataclass
class AssertStmt:
    cond: Expr

@dataclass
class ExprStmt:
    expr: Expr                    # procedure call, writeln(...), incr(x), ignore(...), etc.

@dataclass
class NoopStmt:
    pass
```

For loops notes:
* `for i range a to b [step s] [until c] do ... end for;`
* `for i range a downto b [step s] [until c] do ... end for;`
* `for x range expr [until c] do ... end for;` -> container=True, var="x", expr=...
* `for x key k range expr [until c] do ... end for;` -> var="x", key_var="k", container=True
* `for key k range expr [until c] do ... end for;` -> var=None, key_var="k", container=True
* Numeric bounds inclusive. `until` is checked before each iteration body.

### Expressions

```python
@dataclass
class Literal(Expr):
    value: object                # int | float | str | bool | None
    kind: str                    # "int" | "bigint" | "float" | "bool" | "char" | "string" | "null"

@dataclass
class Name(Expr):
    name: str

@dataclass
class Unary(Expr):
    op: str                      # "-", "+", "not", "~", "!", "conj"
    expr: Expr

@dataclass
class Binary(Expr):
    op: str
    left: Expr
    right: Expr
    # operators: + - * / div rem mdiv ceilDiv mod ** << >> & >< | = <> < > <= >=
    #            and or xor in "not in" times mult find lpad rpad lpad0 sci exp radix RADIX digits val <&

@dataclass
class Ternary(Expr):
    cond: Expr
    then_expr: Expr
    else_expr: Expr

@dataclass
class Call(Expr):
    name: str                    # called function/type-conversion/builtin name
    args: list[Expr]

@dataclass
class Index(Expr):
    base: Expr
    index: Expr

@dataclass
class Slice(Expr):               # base[a .. b], base[.. b], base[a ..], base[a len n], base[a fixLen n]
    base: Expr
    kind: str                    # ".." | "len" | "fixLen"
    start: Expr | None
    end: Expr | None
    length: Expr | None = None

@dataclass
class Field(Expr):               # base.name ; Type.value and integer.first also come through here
    base: Expr
    name: str

@dataclass
class ArrayLit(Expr):            # [] (a,b), [0] (a,b), [2] (a,b), [char] (..)
    elements: list[Expr]
    start: Expr | None = None    # None means default 1

@dataclass
class ArrayGen(Expr):            # [a .. b] times v  /  [a len n] times v
    start: Expr
    stop: Expr | None = None
    length: Expr | None = None
    value: Expr | None = None
    mode: str = "range"          # "range" | "len"

@dataclass
class SetLit(Expr):
    elements: list[Expr]         # may contain RangeExpr

@dataclass
class RangeExpr(Expr):           # `a .. b` inside set literals / generator brackets
    start: Expr
    end: Expr
```

Operator precedence follows `references/seed7/lib/syntax.s7i`: smaller priority number
binds tighter. From tightest: postfix (`.field`, `[...]`, `(args)`, `Type.value`),
`**` (4, right associative), unary `+ - ~ conj` and `!` (4-5), `* / div rem mdiv
ceilDiv mod << >>` (6), `+ -` (7), `times mult find` (8), `&` and `>< |` (10-11),
comparisons and `in`/`not in` (12), prefix `not` (13), `and` (14), `or` (15),
ternary and `lpad/rpad/lpad0/sci/exp/radix/RADIX/digits/val` (16-17), `<&` (18).
So `"x" <& a + b` is `"x" <& (a + b)`, `not a = b` is `not (a = b)`, and
`a + b <& c = d` groups arithmetic first, then `<&` looser than comparisons.
`and`/`or` are left-assoc; comparisons non-assoc; `**` right-assoc.
`Type.value` is ordinary postfix `Field`.
Calls on a non-name callee may raise ParseError (corpus calls names).

Lexer requirements:

* UTF-8 source; BOM tolerated. Comments `(* ... *)` nest; `#` to end of line, but `#`
  inside based integer literals like `16#FF` and inside strings/chars is data.
  `$ include "file";` / `include "file";`; `$ system ...;` skipped; unknown `$ ...;`
  pragmas skipped to `;`.
* Identifiers: letters/underscore then alnum/underscore (Unicode letters allowed).
* Integer literals: decimal `123`, underscores allowed; based `16#FF`, `8#177`,
  `2#1010`; a trailing `_` marks bigInteger (e.g. `123_`); values that don't fit i64
  should be emitted as `kind="bigint"`.
* Float literals: `1.0`, `1e6`, `1E+6`, `2.5e-3`, underscores allowed.
* Char literal `'x'`, escapes: `\a \b \e \f \n \r \t \v \\ \' \"`, `\A`..`\Z` -> control
  chars 1..26, `\ddd;` decimal (including based like `\16#20;`). Unicode chars allowed.
* String literal `"..."`: same escapes; `\\` followed only by whitespace/comments then
  `\\` is a line continuation and contributes nothing; decode to Python `str`.
* Newlines are whitespace; semicolons separate statements; optional semicolon before
  block-closing keywords, after `end ...`, and at EOF.

Error quality: `ParseError` includes file:line:col and offending token, plus expected hint.

The parser must parse all 1,298 `.sd7` files under `references/TheAlgorithms-Seed7` with
`include_dirs=["references/TheAlgorithms-Seed7/lib"]` and default stdlib skipping.

Put unit tests in `compiler/rs7c/frontend/tests/` (unittest or pytest).
Do not edit files outside `compiler/rs7c/frontend/`.
