"""Seed7 lexer."""
from __future__ import annotations

import re

from .errors import ParseError

INT64_MAX = (1 << 63) - 1


class Token:
    __slots__ = ("kind", "value", "line", "col", "text")

    def __init__(self, kind, value, line, col, text=""):
        self.kind = kind        # id int bigint float char str op eof
        self.value = value
        self.line = line
        self.col = col
        self.text = text

    def __repr__(self):
        return f"Token({self.kind},{self.value!r},{self.line}:{self.col})"

    def describe(self) -> str:
        if self.kind == "eof":
            return "end of file"
        if self.kind in ("id", "op"):
            return f"'{self.value}'"
        return f"{self.kind} literal {self.text or self.value!r}"


_ID = re.compile(r"[^\W\d]\w*")
_DIGITS = re.compile(r"\d+(?:_(?=\d)\d+)*")
_BASED = re.compile(r"[0-9A-Za-z]+(?:_(?=[0-9A-Za-z])[0-9A-Za-z]+)*")
_FRAC = re.compile(r"\.\d+(?:_(?=\d)\d+)*")
_EXP = re.compile(r"[eE][+-]?\d+(?:_(?=\d)\d+)*")
_NUMESC = re.compile(r"(\d+)(?:#([0-9A-Za-z]+))?;")
_OPS = [
    "><:=", "<<:=", ">>:=", "::=", "+:=", "-:=", "*:=", "/:=", "&:=", "|:=", "@:=",
    ":=", "<&", "<=", ">=", "<>", "<<", ">>", "><", "**", "..", "->",
]
_OP_RE = re.compile("|".join(re.escape(o) for o in _OPS) + r"|[-+*/=<>&|!~^?:.@$%,;()\[\]{}\\]")

_SIMPLE_ESC = {
    "a": "\a", "b": "\b", "e": "\x1b", "f": "\f", "n": "\n", "r": "\r",
    "t": "\t", "v": "\v", "\\": "\\", "'": "'", '"': '"',
}
_WSCHARS = " \t\r\f\v\ufeff\u00a0"


def tokenize(src: str, path: str = "<string>") -> list[Token]:
    toks: list[Token] = []
    n = len(src)
    pos = 0
    line = 1
    line_start = 0  # index of first char of current line

    def err(msg, p):
        raise ParseError(msg, path, line, p - line_start + 1)

    while pos < n:
        c = src[pos]
        if c in _WSCHARS:
            pos += 1
            continue
        if c == "\n":
            pos += 1
            line += 1
            line_start = pos
            continue
        col = pos - line_start + 1
        if c == "#":
            e = src.find("\n", pos)
            pos = n if e < 0 else e
            continue
        if c == "(" and src.startswith("(*", pos):
            depth = 1
            sline, scol = line, col
            p = pos + 2
            while depth:
                a = src.find("(*", p)
                b = src.find("*)", p)
                if b < 0:
                    raise ParseError("unterminated comment", path, sline, scol)
                if 0 <= a < b:
                    nxt, depth = a, depth + 1
                else:
                    nxt, depth = b, depth - 1
                cnt = src.count("\n", p, nxt)
                if cnt:
                    line += cnt
                    line_start = src.rfind("\n", p, nxt) + 1
                p = nxt + 2
            pos = p
            continue
        if c.isdigit():
            m = _DIGITS.match(src, pos)
            digits = m.group()
            end = m.end()
            if src.startswith("#", end):
                mb = _BASED.match(src, end + 1)
                if not mb:
                    err("malformed based integer literal", pos)
                base = int(digits.replace("_", ""))
                if not 2 <= base <= 36:
                    err(f"invalid integer base {base}", pos)
                try:
                    val = int(mb.group().replace("_", ""), base)
                except ValueError:
                    err("invalid digit in based integer literal", pos)
                end = mb.end()
                big = src.startswith("_", end)
                if big:
                    end += 1
                kind = "bigint" if big or val > INT64_MAX else "int"
                toks.append(Token(kind, val, line, col, src[pos:end]))
                pos = end
                continue
            is_float = False
            fm = _FRAC.match(src, end)
            if fm:
                is_float = True
                end = fm.end()
            em = _EXP.match(src, end)
            if em:
                is_float = True
                end = em.end()
            if is_float:
                toks.append(Token("float", float(src[pos:end].replace("_", "")), line, col, src[pos:end]))
                pos = end
                continue
            val = int(digits.replace("_", ""))
            big = src.startswith("_", end)
            if big:
                end += 1
            kind = "bigint" if big or val > INT64_MAX else "int"
            toks.append(Token(kind, val, line, col, src[pos:end]))
            pos = end
            continue
        if c.isalpha() or c == "_":
            m = _ID.match(src, pos)
            if m:
                toks.append(Token("id", m.group(), line, col))
                pos = m.end()
                continue
        if c == '"':
            p = pos + 1
            out = []
            sline = line
            while True:
                if p >= n:
                    raise ParseError("unterminated string literal", path, sline, col)
                ch = src[p]
                if ch == '"':
                    p += 1
                    break
                if ch == "\n":
                    raise ParseError("newline in string literal", path, line, col)
                if ch == "\\":
                    s, p, nl = _escape(src, p + 1, path, line, p - line_start + 1)
                    if nl:
                        line += nl
                        line_start = src.rfind("\n", 0, p) + 1
                    out.append(s)
                    continue
                out.append(ch)
                p += 1
            toks.append(Token("str", "".join(out), sline, col, src[pos:p]))
            pos = p
            continue
        if c == "'":
            p = pos + 1
            if p >= n:
                err("unterminated character literal", pos)
            ch = src[p]
            if ch == "\\":
                s, p, nl = _escape(src, p + 1, path, line, p - line_start + 1, in_char=True)
                if nl or len(s) != 1:
                    err("malformed character literal", pos)
            elif ch == "'" and p + 1 < n and src[p + 1] == "'":
                s = "'"
                p += 1
            elif ch == "\n":
                err("malformed character literal", pos)
            else:
                s = ch
                p += 1
            if p >= n or src[p] != "'":
                err("unterminated character literal", pos)
            p += 1
            toks.append(Token("char", s, line, col, src[pos:p]))
            pos = p
            continue
        m = _OP_RE.match(src, pos)
        if m:
            toks.append(Token("op", m.group(), line, col))
            pos = m.end()
            continue
        err(f"unexpected character {c!r}", pos)
    toks.append(Token("eof", None, line, pos - line_start + 1))
    return toks


def _escape(src: str, p: int, path: str, line: int, col: int, in_char: bool = False):
    """Decode an escape; ``p`` points just after the backslash.

    Returns (text, new_pos, newlines_consumed)."""
    n = len(src)
    if p >= n:
        raise ParseError("unterminated escape sequence", path, line, col)
    c = src[p]
    if c in _SIMPLE_ESC:
        return _SIMPLE_ESC[c], p + 1, 0
    if c.isdigit():
        m = _NUMESC.match(src, p)
        if not m:
            raise ParseError("malformed numeric escape (expected \\<digits>;)", path, line, col)
        if m.group(2):
            v = int(m.group(2), int(m.group(1)))
        else:
            v = int(m.group(1))
        if v > 0x10FFFF:
            # Seed7 chars are 32-bit; Rust `char` only covers Unicode scalars.
            # In character literals keep the U+FFFE sentinel.  In string
            # literals encode the value as three private-use chars
            # (U+F0000 + 11-bit groups); the runtime decodes the triple
            # back to the code point for old-UTF-8 encoding (parseStri,
            # toUtf8).
            if in_char:
                return "\uFFFE", m.end(), 0
            base = 0xF0000
            trip = "".join(
                chr(base + ((v >> shift) & 0x7FF)) for shift in (22, 11, 0)
            )
            return trip, m.end(), 0
        return chr(v), m.end(), 0
    if c in " \t\r\n\f\v" or src.startswith("(*", p) or c == "#":
        q = p
        while q < n:
            if src[q] in " \t\r\f\v":
                q += 1
            elif src[q] == "\n":
                q += 1
            elif src.startswith("(*", q):
                d = 1
                q += 2
                while d and q < n:
                    a = src.find("(*", q)
                    b = src.find("*)", q)
                    if b < 0:
                        raise ParseError("unterminated comment in string continuation", path, line, col)
                    if 0 <= a < b:
                        d += 1
                        q = a + 2
                    else:
                        d -= 1
                        q = b + 2
            elif src[q] == "#":
                e = src.find("\n", q)
                q = n if e < 0 else e
            else:
                break
        if q < n and src[q] == "\\":
            return "", q + 1, src.count("\n", p, q)
        raise ParseError("malformed line continuation in string", path, line, col)
    if "A" <= c <= "Z":
        return chr(ord(c) - 64), p + 1, 0
    raise ParseError(f"unknown escape sequence \\{c}", path, line, col)
