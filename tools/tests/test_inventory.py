#!/usr/bin/env python3
"""Tests for inventory.py: comment/string stripping, includes, features."""

import sys
import tempfile
import unittest
from pathlib import Path

TESTS_DIR = Path(__file__).resolve().parent
TOOLS_DIR = TESTS_DIR.parent
sys.path.insert(0, str(TOOLS_DIR))

import inventory as inv  # noqa: E402

BUILD_DIR = TOOLS_DIR / "build" / "test-tmp"


class StripCodeTests(unittest.TestCase):
    def test_string_and_comments_blinded(self):
        src = '"or if end" or (* if or *) x # if or\nreal or'
        out = inv.strip_code(src)
        words = inv.WORD.findall(out)
        # Only the two real `or` tokens (after the string, on the last line)
        # survive; every `if` is inside a string or comment.
        self.assertEqual(words.count("if"), 0)
        self.assertEqual(words.count("or"), 2)

    def test_nested_comment(self):
        out = inv.strip_code("(* outer (* inner if *) still if *) real if")
        self.assertEqual([w for w in inv.WORD.findall(out) if w == "if"], ["if"])

    def test_escaped_quote_in_string(self):
        out = inv.strip_code('"a\\"b or" or')
        self.assertEqual(inv.WORD.findall(out).count("or"), 1)

    def test_char_literals(self):
        out = inv.strip_code("'\"' or '\\\\' or")
        self.assertEqual(inv.WORD.findall(out).count("or"), 2)

    def test_string_line_continuation_preserves_line(self):
        src = '"line one \\\ncontinued or" after or'
        out = inv.strip_code(src)
        self.assertEqual(out.count("\n"), 1)
        self.assertEqual(inv.WORD.findall(out).count("or"), 1)  # only the real one
        self.assertIn("after", out)

    def test_hash_inside_string_is_not_comment(self):
        out = inv.strip_code('"a # not comment" run # comment\nrun')
        self.assertEqual(inv.WORD.findall(out).count("run"), 2)


class IncludeTests(unittest.TestCase):
    def test_both_forms_and_commented_out(self):
        src = ('$ include "seed7_05.s7i";\n'
               '  include "stdio.s7i";\n'
               '(* include "nope.s7i"; *)\n'
               '# include "alsono.s7i";\n'
               'const proc: main is func begin end func;\n')
        self.assertEqual(inv.find_includes(src, inv.strip_code(src)),
                         ["seed7_05.s7i", "stdio.s7i"])


class AggregateTests(unittest.TestCase):
    def setUp(self):
        BUILD_DIR.mkdir(parents=True, exist_ok=True)
        self.tmp = Path(tempfile.mkdtemp(prefix="inv-", dir=BUILD_DIR))

    def tearDown(self):
        import shutil
        shutil.rmtree(self.tmp, ignore_errors=True)

    def _agg(self, files):
        for rel, body in files.items():
            p = self.tmp / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(body, encoding="utf-8")
        agg = inv.Aggregate(set())
        for rel in files:
            agg.add("algorithms", self.tmp, self.tmp / rel)
        return agg

    def test_counts_exclude_comments_and_strings(self):
        agg = self._agg({"a.sd7": (
            '$ include "seed7_05.s7i";\n'
            '(* if while or end *)\n'
            'const proc: main is func begin writeln("if while"); if TRUE then writeln("x"); end if; end func; # if\n')})
        self.assertEqual(agg.keywords["if"], 2)       # real if + end if (one `if` word each? if + end-if statement)
        self.assertEqual(agg.keywords["while"], 0)
        self.assertEqual(agg.includes["seed7_05.s7i"], 1)
        data = agg.to_dict("test")
        self.assertIn("algorithms", data["per_corpus"])
        self.assertEqual(data["per_corpus"]["algorithms"]["includes"], [("seed7_05.s7i", 1)])

    def test_socket_feature_from_include(self):
        agg = self._agg({"a.sd7": (
            '$ include "seed7_05.s7i";\n  include "socket.s7i";\n'
            'const proc: main is func begin writeln("socket http"); end func;\n')})
        self.assertEqual(agg.features["socket"], [1, 1])
        self.assertEqual(agg.features["http"], [0, 0])  # word only inside a string: not counted

    def test_ref_param_feature(self):
        agg = self._agg({"a.sd7": (
            'const func integer: f (ref x: integer, in y: integer) is func '
            'result var integer: f is x; begin return f; end func;\n')})
        self.assertEqual(agg.features["ref param"][0], 1)

    def test_render_md_mentions_per_corpus(self):
        agg = self._agg({"a.sd7": "const proc: main is func begin end func;\n"})
        md = inv.render_md(agg.to_dict("test"))
        self.assertIn("## Per-corpus top keywords", md)
        self.assertIn("### algorithms", md)


if __name__ == "__main__":
    unittest.main()
