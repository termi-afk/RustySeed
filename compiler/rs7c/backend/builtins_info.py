"""Static knowledge about runtime builtins (names that may collide with user
overloads, builtins that mutate their arguments, result types)."""

from __future__ import annotations

# Builtins that take `inout` arguments: addressable args are always passed as cells.
MUTATING = frozenset({
    "incr", "decr", "incl", "excl", "insert", "remove", "flip", "sort", "shuffle",
    "swap", "readln", "read", "getln", "gets", "getc", "append", "truncate",
    "rand_seed", "setRandSeed",
})

# Names the runtime provides; a user function with one of these names may
# overload it, so unresolved calls must fall back to the builtin.
BUILTIN_NAMES = frozenset("""
abs acos asin atan atan2 bigInteger bigRational bin32 bin64 bitLength bytes card ceil char chr
compare complex conj contains cos cosh count decr denominator digits dir empty endsWith eof
exit exp flip float floor flt gcd getenv getln hash head high im incl incr index insert integer
isDigit isInfinity isLetter isLower isNaN isFinite isUpper isWhiteSpace join keys lcm length
literal ln log log10 log2 lower lowestSetBit lpad ltrim max maxIdx min minIdx name numerator
odd open ord path pos pow pred rand rational re read readln remove replace reverse round
rpad rpos rtrim sin sinh sort split sqrt startsWith str string substr succ tail tan tanh
trim trunc upper values write writeln ignore sqrAbs arg width sha256 md5 sha1 sha512
getf putf time now year month day hour minute second argv_ fract round10 swap
""".split())

_INT = "integer"
_STR = "string"
_FLT = "float"
_BOOL = "boolean"

# builtin name -> result type name, or "arg0" (type of first argument)
RET_TYPES = {
    "length": _INT, "ord": _INT, "compare": _INT, "pos": _INT, "rpos": _INT,
    "minIdx": _INT, "maxIdx": _INT, "card": _INT, "trunc": _INT, "round": _INT,
    "integer": _INT, "bitLength": _INT, "numerator": _INT, "denominator": _INT,
    "gcd": "arg0", "abs": "arg0", "succ": "arg0", "pred": "arg0", "min": "arg0",
    "max": "arg0", "sqr": "arg0",
    "str": _STR, "string": _STR, "lower": _STR, "upper": _STR, "trim": _STR,
    "ltrim": _STR, "rtrim": _STR, "replace": _STR, "join": _STR, "literal": _STR,
    "lpad": _STR, "rpad": _STR, "substr": _STR, "getln": _STR, "readln": _STR,
    "chr": "char", "char": "char",
    "float": _FLT, "flt": _FLT, "sqrt": _FLT, "sin": _FLT, "cos": _FLT, "tan": _FLT,
    "asin": _FLT, "acos": _FLT, "atan": _FLT, "atan2": _FLT, "exp": _FLT,
    "ln": _FLT, "log": _FLT, "log10": _FLT, "log2": _FLT, "floor": _FLT,
    "ceil": _FLT, "sinh": _FLT, "cosh": _FLT, "tanh": _FLT,
    "odd": _BOOL, "isDigit": _BOOL, "isLetter": _BOOL, "isUpper": _BOOL,
    "isLower": _BOOL, "isWhiteSpace": _BOOL, "startsWith": _BOOL, "endsWith": _BOOL,
    "isNaN": _BOOL, "isInfinity": _BOOL, "eof": _BOOL, "contains": _BOOL,
    "bigInteger": "bigInteger", "rational": "rational", "bigRational": "bigRational",
}
