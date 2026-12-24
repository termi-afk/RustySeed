"""Deterministic, injective Seed7 identifier -> Rust identifier encoding.

Encoding of the *body* of an identifier:

* ASCII letters and digits are kept,
* ``_`` becomes ``__``,
* every other character becomes ``_x<hex>_`` (hex of the code point).

Decoding is unambiguous (after a ``_`` comes either ``_`` or ``x``), so two
different Seed7 names never collide.  Every kind of generated item uses its own
prefix (``v_`` locals, ``a_`` raw arguments, ``g_`` globals, ``uf_`` user
functions, ``rs7_`` helpers), so identifiers never clash with Rust keywords or
with each other.
"""

from __future__ import annotations


def enc(name: str) -> str:
    out = []
    for ch in name:
        if ch.isascii() and ch.isalnum():
            out.append(ch)
        elif ch == "_":
            out.append("__")
        else:
            out.append("_x%x_" % ord(ch))
    return "".join(out)


def local_name(name: str) -> str:
    # `lv_` avoids collisions with runtime value constructors (`v_int`, `v_bool`, ...).
    return "lv_" + enc(name)


def arg_name(name: str) -> str:
    return "a_" + enc(name)


def global_name(name: str) -> str:
    return "g_" + enc(name)


def func_name(name: str, index: int) -> str:
    return "uf_%s_%d" % (enc(name), index)


def default_fn_name(type_name: str) -> str:
    return "rs7_default_" + enc(type_name)


# ---------------------------------------------------------------- literals

def rs_str(s: str) -> str:
    """Rust string literal for ``s``."""
    out = ['"']
    for ch in s:
        o = ord(ch)
        if ch == '"':
            out.append('\\"')
        elif ch == "\\":
            out.append("\\\\")
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif ch == "\t":
            out.append("\\t")
        elif 0x20 <= o < 0x7F:
            out.append(ch)
        elif 0xD800 <= o <= 0xDFFF:
            # Lone surrogates ride through Rust strings as private-use
            # sentinels (U+E000..U+E0FF); the runtime encodes them back
            # to WTF-8 where Seed7 semantics require it (parseStri).
            out.append("\\u{%x}" % (0xE000 + (o - 0xD800)))
        else:
            out.append("\\u{%x}" % o)
    out.append('"')
    return "".join(out)


def rs_char(ch: str) -> str:
    """Rust char literal for a one-character string."""
    if not ch:
        return "'\\0'"
    o = ord(ch[0])
    if ch == "'":
        return "'\\''"
    if ch == "\\":
        return "'\\\\'"
    if ch == "\n":
        return "'\\n'"
    if ch == "\r":
        return "'\\r'"
    if ch == "\t":
        return "'\\t'"
    if 0x20 <= o < 0x7F:
        return "'%s'" % ch[0]
    if 0xD800 <= o <= 0xDFFF:
        return "'\\u{%x}'" % (0xE000 + (o - 0xD800))
    return "'\\u{%x}'" % o
