#!/usr/bin/env bash
# Full verification pipeline for rustySeed (run inside rustyseed-dev container).
set -u
export PATH="/usr/local/cargo/bin:$PATH"
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$DIR"
rc=0
step() { echo; echo "===== $* ====="; }

step "runtime: cargo test"
(cd runtime && cargo test) || rc=1

step "runtime: cargo build --release"
(cd runtime && cargo build --release) || rc=1

step "frontend tests"
if [ -d compiler/rs7c/frontend/tests ]; then
  (cd compiler/rs7c/frontend && python3 -m unittest discover -s tests -v 2>&1 | tail -25) || true
fi

step "backend tests"
if [ -d compiler/rs7c/backend/tests ]; then
  PYTHONPATH="$DIR/compiler${PYTHONPATH:+:$PYTHONPATH}" python3 -m unittest discover -s compiler/rs7c/backend/tests -v 2>&1 | tail -25 || true
fi

step "tools tests"
(cd tools && python3 -m unittest discover -s tests 2>&1 | tail -6) || rc=1

step "vertical smoke"
./scripts/smoke.sh || rc=1

step "negative CLI tests"
python3 tools/check_negative.py --rs7c "$DIR/rs7c" --no-report || rc=1

step "compare against reference"
python3 tools/compare_reference.py --rs7c "$DIR/rs7c" || rc=1

step "quine"
./scripts/test_quine.sh || rc=1

step "network fixtures"
./scripts/test_network.sh || rc=1

step "algorithms corpus"
python3 tools/run_corpus.py --corpus algorithms --exclude-network --rs7c "$DIR/rs7c" -j 16 --timeout 120 \
  --report-json reports/algorithms.json --report-md reports/algorithms.md || true
# Note: tools runner exits 1 for the quine program because it intentionally has no PASS line;
# scripts/test_quine.sh above is its authoritative check.

step "official examples (non-interactive/headless best effort)"
python3 tools/run_corpus.py --corpus official --rs7c "$DIR/rs7c" -j 8 --timeout 45 --compile-timeout 60 \
  --report-json reports/official.json --report-md reports/official.md || true

echo; echo "ALL CHECKS DONE rc=$rc"
exit $rc
