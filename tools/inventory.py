#!/usr/bin/env python3
"""Corpus inventory for the Seed7 sources used by rustySeed.

Analyses the algorithms corpus (TheAlgorithms-Seed7) and the official examples
(seed7/prg) and writes reports/inventory.json and reports/inventory.md.

Measured per corpus and category: file and line counts, `$ include` frequency,
keyword and operator frequency, declaration counts, type-declaration kinds, feature
presence (new struct, hash, case, bigInteger, ...), calls to library names, and
calls to names that are neither declared in the same file nor in the library.

Method notes:
  * Comments and string/char literals are blanked before token counting
    (`strip_code`): nested `(* ... *)`, `#` comments, "..." strings (including
    backslash-newline continuations) and '..' char literals never contribute
    keywords, operators, calls, declarations or features.  Include lines are
    the one exception: the filename lives inside a string, so includes are
    detected on the stripped line (`include "..."`) and the filename is then
    read back from the raw line -- a commented-out include is not counted.
  * Both include forms are counted: `$ include "x.s7i";` (first include) and
    the following bare `include "x.s7i";` lines.
  * "Library names" are declared with `const func|proc ... name` or `const type: name`
    in every .s7i under the two lib/ directories. This is a regex approximation,
    not a parser.
  * "Declared in file" uses the same regex on the file itself.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import re
import statistics
from collections import Counter, defaultdict
from pathlib import Path

TOOLS_DIR = Path(__file__).resolve().parent
REFERENCES = Path("/work/references")
ROOTS = {
    "algorithms": REFERENCES / "TheAlgorithms-Seed7",
    "official": REFERENCES / "seed7" / "prg",
}
LIB_DIRS = [REFERENCES / "seed7" / "lib", REFERENCES / "TheAlgorithms-Seed7" / "lib"]

KEYWORDS = set("""
if elsif else end while until do repeat for to downto key of case when otherwise begin
func proc return result local const var type is new struct enum hash array set forward
include in inout out ref val raise assert noop block exception catch and or not xor
div mod rem mdiv mult times lpad rpad sci then ticks loop
""".split())

DECL_CALLABLE = re.compile(r"\bconst\s+(?:func|proc)\s*[^:;]*:\s*([A-Za-z_]\w*)")
DECL_TYPE = re.compile(
    r"\bconst\s+type\s*:\s*([A-Za-z_]\w*)\s+is\s+(new\s+\w+|array\b|hash\b|set\b|[A-Za-z_]\w*)")
CALL = re.compile(r"\b([A-Za-z_]\w*)\s*\(")
WORD = re.compile(r"[A-Za-z_]\w*")
OPERATOR = re.compile(r"[-+*/<>=!&|@:^%~?.\\]+")
INCLUDE = re.compile(r'^\s*\$?\s*include\s*"([^"]+)"', re.M)
INCLUDE_LINE = re.compile(r'^\s*\$?\s*include\s*"([^"]+)"')
INCLUDE_CODE = re.compile(r'^\s*\$?\s*include\s*"')

FEATURES = {
    "new struct": r"\bnew\s+struct\b",
    "new enum": r"\bnew\s+enum\b",
    "hash literal/type": r"\bhash\s*\[",
    "array type/literal": r"\barray\s+\w",
    "set of": r"\bset\s+of\b",
    "case statement": r"\bcase\b",
    "block/exception": r"\bblock\b",
    "catch": r"\bcatch\b",
    "raise": r"\braise\b",
    "assert": r"\bassert\b",
    "bin64": r"\bbin64\b",
    "bin32": r"\bbin32\b",
    "bigInteger": r"\bbigInteger\b",
    "bigRational": r"\bbigRational\b",
    "rational": r"\brational\b",
    "float": r"\bfloat\b",
    "complex": r"\bcomplex\b",
    "bitset": r"\bbitset\b",
    "socket": r"\bsocket\b",
    "http": r"\bhttp\b",
    "time/duration": r"\b(time|duration)\b",
    "hash functions (sha/md5/des/aes)": r"\b(sha256|sha512|sha1|md5|des|aes|blowfish|crypt|msgdigest)\b",
    "file open": r"\bopen\s*\(",
    "file/keyboard input": r"\b(getc|gets|readln|read|KEYBOARD|keyboard)\b",
    "ref param": r"\bref\s+\w+\s*:",
    "inout param": r"\binout\s+\w",
    "out param": r"\bout\s+\w+\s*:",
    "in var param": r"\bin\s+var\b",
    "val param": r"\bval\s+\w+\s*:",
    "forward declaration": r"\bforward\s*;",
    "repeat/until": r"\brepeat\b",
    "downto": r"\bdownto\b",
    "for key": r"\bfor\s+key\b",
    "for ... range": r"\bfor\s+\w+\s+range\b",
    "for each (in)": r"\bfor\s+\w+\s+(?:range\s+)?in\b",
    "slice a..b": r"\[\s*[^\]\s]*\s*\.\.",
    "times": r"\btimes\b",
    "len": r"\blen\b",
    "lpad/rpad": r"\b[lr]pad0?\b",
    "sci": r"\bsci\b",
    "concat-assign &:=": r"&:=",
    "append-assign @:=": r"@:=",
    "concat <&": r"<&",
    "ternary ?:": r"\?\s*[^;]*:",
    "user operator decl": r"const\s+(?:func|proc)\s*[^:;]*:\s*\(\s*in\b",
    "enum literal/type": r"\benum\b",
    "local block": r"\blocal\b",
    "is func (inline body)": r"\bis\s+func\b",
    "random": r"\b(rand|srand|rand_seed|random)\b",
    "os/system/env": r"\b(getenv|system|command|os\b)",
    "sleep/timing": r"\b(sleep|clock|ticks)\b",
    "integer overflow ops": r"\b(bitLength|lowestSetBit|highestSetBit)\b",
    "pragma $ (non-include)": r"^\s*\$\s*(?!include)\w+",
}


def strip_code(text: str) -> str:
    """Blank out comments and string/char literals; keep newlines and offsets."""
    out = []
    i, n, depth = 0, len(text), 0
    while i < n:
        c = text[i]
        if depth:
            if text.startswith("(*", i):
                depth += 1
                out.append("  ")
                i += 2
            elif text.startswith("*)", i):
                depth -= 1
                out.append("  ")
                i += 2
            else:
                out.append("\n" if c == "\n" else " ")
                i += 1
        elif text.startswith("(*", i):
            depth = 1
            out.append("  ")
            i += 2
        elif c == "#":
            j = text.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
        elif c == '"':
            # Blank the literal, but preserve newlines (incl. a backslash at
            # end-of-line continuing the string) so line numbers stay aligned.
            j = i + 1
            buf = ['"']
            while j < n:
                ch = text[j]
                if ch == '"':
                    buf.append('"')
                    j += 1
                    break
                if ch == "\n":
                    break
                if ch == "\\" and j + 1 < n:
                    buf.append(" " + ("\n" if text[j + 1] == "\n" else " "))
                    j += 2
                    continue
                buf.append(" ")
                j += 1
            out.append("".join(buf))
            i = j
        elif c == "'":
            j = i + 1
            if j < n and text[j] == "\\":
                j += 2
            else:
                j += 1
            if j < n and text[j] == "'":
                out.append("'" + " " * (j - i - 1) + "'")
                i = j + 1
            else:
                out.append(c)
                i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def library_names(dirs) -> set:
    names = set()
    for d in dirs:
        if not d.is_dir():
            continue
        for path in d.rglob("*.s7i"):
            text = strip_code(path.read_text(encoding="utf-8", errors="replace"))
            names.update(DECL_CALLABLE.findall(text))
            names.update(m.group(1) for m in DECL_TYPE.finditer(text))
    return names


def find_includes(raw: str, stripped: str) -> list:
    """Include filenames in source order.

    A line counts only if `include "..."` survives comment/string stripping
    (so includes inside comments are ignored); the filename itself is read
    from the raw line because stripping blanks string contents.
    """
    found = []
    for raw_line, code_line in zip(raw.splitlines(), stripped.splitlines()):
        if INCLUDE_CODE.match(code_line):
            m = INCLUDE_LINE.match(raw_line)
            if m:
                found.append(m.group(1))
    return found


class Aggregate:
    def __init__(self, libnames: set):
        self.lib = libnames
        self.files = []                       # per-file records
        self.cat_files = Counter()
        self.cat_lines = Counter()
        self.cat_code = Counter()
        self.includes = Counter()
        self.include_files = Counter()
        self.keywords = Counter()
        self.operators = Counter()
        self.decl = Counter()
        self.type_kinds = Counter()
        self.type_names = Counter()
        self.features = {name: [0, 0] for name in FEATURES}
        self.feature_files = defaultdict(list)
        self.lib_calls = Counter()
        self.lib_call_files = defaultdict(set)
        self.user_calls = Counter()
        self.undeclared = Counter()
        self.undeclared_files = defaultdict(set)
        self.compiled = {k: re.compile(v, re.M) for k, v in FEATURES.items()}
        self.kw_by_corpus = defaultdict(Counter)
        self.op_by_corpus = defaultdict(Counter)
        self.inc_by_corpus = defaultdict(Counter)

    def add(self, corpus: str, root: Path, path: Path) -> None:
        raw = path.read_text(encoding="utf-8", errors="replace")
        rel = path.relative_to(root).as_posix()
        category = rel.split("/")[0] if "/" in rel else root.name
        stripped = strip_code(raw)
        lines = raw.count("\n") + (0 if raw.endswith("\n") or not raw else 1)
        code_lines = sum(1 for ln in stripped.splitlines() if ln.strip())
        key = f"{corpus}/{category}"
        self.cat_files[(corpus, category)] += 1
        self.cat_lines[(corpus, category)] += lines
        self.cat_code[(corpus, category)] += code_lines
        inc_list = find_includes(raw, stripped)
        self.files.append({"corpus": corpus, "id": rel, "lines": lines, "code_lines": code_lines,
                           "has_include": bool(inc_list)})

        seen_inc = set(inc_list)
        for inc in inc_list:
            self.includes[inc] += 1
        for inc in seen_inc:
            self.include_files[inc] += 1
        self.inc_by_corpus[corpus].update(inc_list)

        kw = [w for w in WORD.findall(stripped) if w in KEYWORDS]
        self.keywords.update(kw)
        self.kw_by_corpus[corpus].update(kw)
        ops = OPERATOR.findall(stripped)
        self.operators.update(ops)
        self.op_by_corpus[corpus].update(ops)

        declared_here = set()
        for name in DECL_CALLABLE.findall(stripped):
            declared_here.add(name)
        for m in DECL_TYPE.finditer(stripped):
            declared_here.add(m.group(1))
            self.type_names[m.group(1)] += 1
            kind = re.sub(r"\s+", " ", m.group(2))
            self.type_kinds[kind if kind.startswith("new ") or kind in ("array", "hash", "set") else "alias"] += 1
        self.decl["const func decls"] += len(re.findall(r"\bconst\s+func\b", stripped))
        self.decl["const proc decls"] += len(re.findall(r"\bconst\s+proc\b", stripped))
        self.decl["const type decls"] += len(DECL_TYPE.findall(stripped))
        self.decl["forward decls"] += len(re.findall(r"\bforward\s*;", stripped))
        self.decl["operator decls"] += len(re.findall(r"\bconst\s+(?:func|proc)\s*[^:;]*:\s*\(\s*in\b", stripped))
        self.decl["var decls (var keyword)"] += len(re.findall(r"\bvar\b", stripped))
        self.decl["local blocks"] += len(re.findall(r"\blocal\b", stripped))

        hits_by_feature = {}
        for name, rx in self.compiled.items():
            hits = rx.findall(stripped)
            hits_by_feature[name] = hits
            if hits:
                self.features[name][0] += 1
                self.features[name][1] += len(hits)
                self.feature_files[name].append(rel)
        # socket/http are mostly pulled in via include files (the type word
        # itself rarely appears in code after stripping), so also count a
        # file once if it includes the corresponding library.
        for feat, incs in (("socket", {"socket.s7i"}),
                           ("http", {"gethttp.s7i", "gethttps.s7i"})):
            if (seen_inc & incs) and not hits_by_feature.get(feat):
                self.features[feat][0] += 1
                self.features[feat][1] += 1
                self.feature_files[feat].append(rel)

        calls = Counter(CALL.findall(stripped))
        for name, count in calls.items():
            if name in KEYWORDS:
                continue
            if name in declared_here:
                self.user_calls[name] += count
            elif name in self.lib:
                self.lib_calls[name] += count
                self.lib_call_files[name].add(rel)
            else:
                self.undeclared[name] += count
                self.undeclared_files[name].add(rel)

    def to_dict(self, generated: str) -> dict:
        per_cat = {}
        for (corpus, cat), n in sorted(self.cat_files.items()):
            per_cat.setdefault(corpus, {})[cat] = {
                "files": n, "lines": self.cat_lines[(corpus, cat)],
                "code_lines": self.cat_code[(corpus, cat)]}
        totals = {}
        for corpus in ROOTS:
            recs = [f for f in self.files if f["corpus"] == corpus]
            if not recs:
                continue
            sizes = [f["lines"] for f in recs]
            totals[corpus] = {
                "files": len(recs),
                "lines": sum(sizes),
                "code_lines": sum(f["code_lines"] for f in recs),
                "median_lines": statistics.median(sizes),
                "max_lines": max(sizes),
                "files_with_includes": sum(1 for f in recs if f["has_include"]),
            }
        largest = sorted(self.files, key=lambda f: f["lines"], reverse=True)[:15]
        return {
            "generated": generated,
            "library_names_known": len(self.lib),
            "totals": totals,
            "categories": per_cat,
            "includes": {"by_occurrence": self.includes.most_common(),
                         "by_file": self.include_files.most_common()},
            "keywords": self.keywords.most_common(),
            "operators": self.operators.most_common(40),
            "declarations": dict(self.decl),
            "type_kinds": self.type_kinds.most_common(),
            "type_names_declared": len(self.type_names),
            "features": {k: {"files": v[0], "occurrences": v[1],
                             "files_list": sorted(self.feature_files[k])[:200]}
                         for k, v in self.features.items()},
            "library_calls": [{"name": n, "sites": c, "files": len(self.lib_call_files[n])}
                              for n, c in self.lib_calls.most_common(120)],
            "per_corpus": {
                corpus: {
                    "keywords": self.kw_by_corpus[corpus].most_common(),
                    "operators": self.op_by_corpus[corpus].most_common(40),
                    "includes": self.inc_by_corpus[corpus].most_common(),
                }
                for corpus in sorted(set(self.kw_by_corpus) | set(self.inc_by_corpus))
            },
            "library_names_used": len(self.lib_calls),
            "user_calls": [{"name": n, "sites": c} for n, c in self.user_calls.most_common(40)],
            "undeclared_calls": [{"name": n, "sites": c, "files": len(self.undeclared_files[n]),
                                  "example": sorted(self.undeclared_files[n])[0]}
                                 for n, c in self.undeclared.most_common(120)],
            "largest_files": largest,
        }


def render_md(data: dict) -> str:
    out = ["# rustySeed corpus inventory", "",
           f"Generated: {data['generated']}  ",
           f"Library names known (from lib/*.s7i): {data['library_names_known']}", "",
           "## Totals", "", "| corpus | files | lines | code lines | median lines | max lines |",
           "|---|---:|---:|---:|---:|---:|"]
    for corpus, t in data["totals"].items():
        out.append(f"| {corpus} | {t['files']} | {t['lines']} | {t['code_lines']} | "
                   f"{t['median_lines']} | {t['max_lines']} |")
    out += ["", "## Files and lines per category", "", "| corpus | category | files | lines | code lines |",
            "|---|---|---:|---:|---:|"]
    for corpus, cats in data["categories"].items():
        for cat, v in sorted(cats.items(), key=lambda kv: -kv[1]["files"]):
            out.append(f"| {corpus} | {cat} | {v['files']} | {v['lines']} | {v['code_lines']} |")

    out += ["", "## Feature presence (files that use it)", "",
            "| feature | files | occurrences | rare (<=3 files) |", "|---|---:|---:|:---:|"]
    for name, v in data["features"].items():
        rare = "yes" if 0 < v["files"] <= 3 else ""
        out.append(f"| {name} | {v['files']} | {v['occurrences']} | {rare} |")

    out += ["", "## Includes", "", "| include | files | occurrences |", "|---|---:|---:|"]
    occ = dict(data["includes"]["by_occurrence"])
    for inc, nfiles in data["includes"]["by_file"][:40]:
        out.append(f"| `{inc}` | {nfiles} | {occ.get(inc, 0)} |")

    out += ["", "## Keywords (token counts, comments and strings excluded)", "",
            "| keyword | count |", "|---|---:|"]
    out += [f"| {k} | {v} |" for k, v in data["keywords"][:45]]

    out += ["", "## Operators (punctuation runs)", "", "| operator | count |", "|---|---:|"]
    out += [f"| `{k}` | {v} |" for k, v in data["operators"][:30]]

    out += ["", "## Declarations", "", "| item | count |", "|---|---:|"]
    out += [f"| {k} | {v} |" for k, v in data["declarations"].items()]
    out += ["", "## Type declaration kinds (`const type: X is ...`)", "", "| kind | count |", "|---|---:|"]
    out += [f"| {k} | {v} |" for k, v in data["type_kinds"]]

    out += ["", "## Library calls (names declared in lib/*.s7i)", "",
            f"{data['library_names_used']} distinct library names are called.", "",
            "| name | call sites | files |", "|---|---:|---:|"]
    out += [f"| `{r['name']}` | {r['sites']} | {r['files']} |" for r in data["library_calls"][:60]]

    out += ["", "## Calls to names not declared in the file or library (called but undeclared)", "",
            "Expected to be helpers from other include files, local declarations the regex cannot see, "
            "or library functions missing from lib/. Review these first.", "",
            "| name | call sites | files | example |", "|---|---:|---:|---|"]
    out += [f"| `{r['name']}` | {r['sites']} | {r['files']} | {r['example']} |"
            for r in data["undeclared_calls"][:80]]

    out += ["", "## Per-corpus top keywords", "",
            "Keyword/operator/include counts split by corpus (comments and strings excluded).", ""]
    for corpus, pc in sorted(data.get("per_corpus", {}).items()):
        top_kw = ", ".join(f"{k}={v}" for k, v in pc["keywords"][:12])
        top_inc = ", ".join(f"{k} ({v})" for k, v in pc["includes"][:8])
        out += [f"### {corpus}", "", f"- Top keywords: {top_kw}", f"- Top includes: {top_inc}", ""]

    out += ["## Largest files", "", "| file | corpus | lines |", "|---|---|---:|"]
    out += [f"| {f['id']} | {f['corpus']} | {f['lines']} |" for f in data["largest_files"]]
    return "\n".join(out) + "\n"


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[1])
    ap.add_argument("--out-dir", default=str(TOOLS_DIR / "reports"))
    args = ap.parse_args(argv)

    libnames = library_names(LIB_DIRS)
    agg = Aggregate(libnames)
    for corpus, root in ROOTS.items():
        if not root.is_dir():
            print(f"inventory: missing corpus root {root}")
            continue
        for path in sorted(root.rglob("*.sd7")):
            if path.is_file():
                agg.add(corpus, root, path)
    generated = dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds")
    data = agg.to_dict(generated)
    out = Path(args.out_dir)
    out.mkdir(parents=True, exist_ok=True)
    (out / "inventory.json").write_text(json.dumps(data, indent=1), encoding="utf-8")
    (out / "inventory.md").write_text(render_md(data), encoding="utf-8")
    for corpus, t in data["totals"].items():
        print(f"{corpus}: {t['files']} files, {t['lines']} lines")
    print(f"wrote {out / 'inventory.md'} and {out / 'inventory.json'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
