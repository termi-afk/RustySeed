"""Type table: alias resolution, canonical spellings, static compatibility."""

from __future__ import annotations

from typing import Optional

SCALARS = frozenset({
    "integer", "float", "boolean", "char", "string", "bigInteger",
    "rational", "bigRational", "complex", "bin64", "bin32",
})

BUILTIN_TYPES = SCALARS | frozenset({
    "bitset", "file", "text", "time", "duration", "color", "void",
    "ref_list", "proc", "type", "PRIMITIVE_FILE", "clib_file", "socket",
})

WIDENING = frozenset({"float", "bigInteger", "rational", "bigRational", "complex", "color", "pixel"})


class Ty:
    """Resolved type.  kind: named | struct | enum | array | hash | set | unknown."""

    __slots__ = ("kind", "name", "elem", "key", "index")

    def __init__(self, kind, name="", elem=None, key=None, index=None):
        self.kind = kind
        self.name = name
        self.elem = elem
        self.key = key
        self.index = index

    @property
    def canon(self) -> str:
        k = self.kind
        if k in ("named", "struct", "enum", "unknown"):
            return self.name
        if k == "array":
            idx = ""
            if self.index is not None and self.index.canon != "integer":
                idx = "[%s] " % self.index.canon
            return "array %s%s" % (idx, self.elem.canon if self.elem else "?")
        if k == "hash":
            return "hash [%s] %s" % (self.key.canon if self.key else "?",
                                     self.elem.canon if self.elem else "?")
        if k == "set":
            return "set of %s" % (self.elem.canon if self.elem else "?")
        return self.name

    @property
    def is_scalar(self) -> bool:
        return self.kind == "named" and self.name in SCALARS

    @property
    def wildcard(self) -> bool:
        """Types the backend cannot check statically or at run time."""
        if self.kind == "unknown":
            return True
        if self.kind == "named":
            return self.name not in BUILTIN_TYPES
        return False

    def __repr__(self):
        return "Ty(%s)" % self.canon


INTEGER = Ty("named", "integer")
FLOAT = Ty("named", "float")
BOOLEAN = Ty("named", "boolean")
CHAR = Ty("named", "char")
STRING = Ty("named", "string")


def named(name: str) -> Ty:
    return Ty("named", name)


def _g(node, attr, default=None):
    return getattr(node, attr, default)


class TypeTable:
    def __init__(self):
        self.decls = {}      # name -> TypeDecl (duck typed)
        self.structs = {}    # name -> list of field VarDecls
        self.struct_parent = {}  # name -> parent struct name (sub ... struct)
        self.enums = {}      # type name -> list of value names
        self.enum_values = {}  # value name -> (type name, ordinal)
        self._cache = {}
        self._active = set()

    # ------------------------------------------------------------- building
    def add_decl(self, d) -> None:
        name = d.name
        self.decls[name] = d
        self._cache.clear()
        fields = _g(d, "struct_fields")
        t = _g(d, "type")
        if fields is None and t is not None and _g(t, "kind") == "struct":
            fields = list(_g(t, "fields", []) or [])
        if fields is not None or _g(d, "is_new_struct", False):
            self.structs[name] = list(fields or [])
            raw = _g(t, "raw", "") if t is not None else ""
            if isinstance(raw, str) and raw.startswith("sub ") and raw.endswith(" struct"):
                parts = raw.split()
                if len(parts) >= 3:
                    self.struct_parent[name] = parts[1]
        ev = _g(d, "enum_values")
        if ev is not None:
            self.enums[name] = list(ev)
            for i, v in enumerate(ev):
                self.enum_values.setdefault(v, (name, i))

    def all_fields(self, name: str) -> list:
        """Own fields preceded by inherited parent fields (parent-first)."""
        seen = set()
        chain = []
        cur = name
        while cur is not None and cur not in seen:
            seen.add(cur)
            chain.append(cur)
            cur = self.struct_parent.get(cur)
        out: list = []
        for c in reversed(chain):
            out.extend(self.structs.get(c, []) or [])
        return out

    def is_type_name(self, name: str) -> bool:
        return name in self.decls or name in BUILTIN_TYPES

    # ------------------------------------------------------------ resolving
    def named(self, name: str) -> Ty:
        if name in self.structs:
            return Ty("struct", name)
        if name in self.enums:
            return Ty("enum", name)
        if name in self._cache:
            return self._cache[name]
        d = self.decls.get(name)
        if d is None or name in self._active:
            return Ty("named", name)
        self._active.add(name)
        try:
            t = _g(d, "type")
            r = self.resolve(t) if t is not None else None
            if r is None or (r.kind == "named" and r.name == name):
                r = Ty("named", name)
        finally:
            self._active.discard(name)
        self._cache[name] = r
        return r

    def resolve(self, tr) -> Optional[Ty]:
        if tr is None:
            return None
        kind = _g(tr, "kind", "named")
        if kind == "named":
            name = _g(tr, "name", "") or _g(tr, "raw", "") or ""
            return self.named(name)
        if kind == "array":
            idx = self.resolve(_g(tr, "index"))
            return Ty("array", elem=self.resolve(_g(tr, "elem")) or Ty("unknown", "?"), index=idx)
        if kind == "hash":
            return Ty("hash", key=self.resolve(_g(tr, "key")) or Ty("unknown", "?"),
                      elem=self.resolve(_g(tr, "elem")) or Ty("unknown", "?"))
        if kind == "set":
            return Ty("set", elem=self.resolve(_g(tr, "elem")) or Ty("unknown", "?"))
        if kind == "subrange":
            return INTEGER
        if kind == "struct":
            return Ty("struct", _g(tr, "raw", "") or "struct")
        return Ty("unknown", _g(tr, "raw", "") or _g(tr, "name", "") or "?")

    # --------------------------------------------------------- compatibility
    def compat(self, arg: Optional[Ty], param: Optional[Ty]) -> str:
        """'yes' | 'maybe' | 'no' -- may a value of static type ``arg`` bind to ``param``?"""
        if param is None or param.wildcard:
            return "yes"
        if arg is None or arg.wildcard:
            return "maybe"
        if arg.canon == param.canon:
            return "yes"
        if arg.kind == "named" and param.kind == "named":
            if arg.name == "integer" and param.name in WIDENING:
                return "yes"
            if arg.name == "bigInteger" and param.name == "integer":
                return "maybe"
            return "no"
        # bitset is the integer/char specialization of a set type.
        if param.kind == "named" and param.name == "bitset" and arg.kind == "set":
            if arg.elem is not None and arg.elem.canon in ("integer", "char"):
                return "yes"
            return "maybe"
        if arg.kind == "named" and arg.name == "bitset" and param.kind == "set":
            if param.elem is not None and param.elem.canon in ("integer", "char"):
                return "yes"
            return "maybe"
        # A file interface value may hold a sub-struct implementation.
        if param.kind == "struct" and arg.kind == "named" and arg.name == "file":
            return "maybe"
        # A sub-struct value may bind to a parent-struct parameter
        # (e.g. apple_object passed where screen_object is expected).
        if arg.kind == "struct" and param.kind == "struct":
            seen = set()
            cur = arg.name
            while cur is not None and cur not in seen:
                if cur == param.name:
                    return "maybe"
                seen.add(cur)
                cur = self.struct_parent.get(cur)
        if arg.kind != param.kind:
            return "no"
        if arg.kind == "array":
            return self._merge(self.compat(arg.elem, param.elem))
        if arg.kind == "hash":
            return self._merge(self.compat(arg.key, param.key), self.compat(arg.elem, param.elem))
        if arg.kind == "set":
            return self._merge(self.compat(arg.elem, param.elem))
        return "no"

    @staticmethod
    def _merge(*rs):
        if "no" in rs:
            return "no"
        if "maybe" in rs:
            return "maybe"
        return "yes"
