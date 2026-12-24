"""Full-corpus regression test for the Seed7 frontend parser."""
import os
import sys
import time
import unittest

RS7C = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
if RS7C not in sys.path:
    sys.path.insert(0, RS7C)

from frontend import parse_file

_REPO_ROOT = os.path.dirname(os.path.dirname(os.path.dirname(RS7C)))
CORPUS = (
    os.environ.get("RS7C_ALGORITHMS_CORPUS")
    or os.path.join(_REPO_ROOT, "references", "TheAlgorithms-Seed7")
    or "/work/references/TheAlgorithms-Seed7"
)


class TestAlgorithmCorpus(unittest.TestCase):
    def test_parse_all_algorithm_programs(self):
        if not os.path.isdir(CORPUS):
            self.skipTest("TheAlgorithms-Seed7 corpus not present")
        files = []
        for d, _, fs in os.walk(CORPUS):
            for f in fs:
                if f.endswith(".sd7"):
                    files.append(os.path.join(d, f))
        files.sort()
        self.assertEqual(len(files), 1298)
        t0 = time.perf_counter()
        failures = []
        for path in files:
            try:
                parse_file(path, include_dirs=[os.path.join(CORPUS, "lib")])
            except Exception as exc:  # noqa: BLE001
                failures.append((path, str(exc)))
        elapsed = time.perf_counter() - t0
        print(f"\nparsed {len(files) - len(failures)}/{len(files)} in {elapsed:.2f}s")
        if failures:
            self.fail("\n".join(f"{p}: {e}" for p, e in failures[:20]))


if __name__ == "__main__":
    unittest.main()
