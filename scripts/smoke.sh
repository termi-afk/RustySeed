#!/usr/bin/env bash
# Quick vertical-slice smoke test for rustySeed.
set -u
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RS7C="$DIR/rs7c"
TMP="${TMPDIR:-/tmp}/rs7c-smoke-$$"
mkdir -p "$TMP"
fail=0
run_one() {
  local src="$1"; shift
  local name; name="$(basename "$src" .sd7)"
  echo "--- $name"
  "$RS7C" build "$src" -o "$TMP/$name" --cache-dir "$TMP/cache" "$@" >/dev/null 2>"$TMP/$name.compile.err"
  local rc=$?
  if [ $rc -ne 0 ]; then echo "COMPILE FAIL"; tail -25 "$TMP/$name.compile.err"; fail=1; return; fi
  timeout 20 "$TMP/$name" >"$TMP/$name.out" 2>"$TMP/$name.err"
  rc=$?
  if [ $rc -ne 0 ]; then echo "RUN FAIL rc=$rc"; tail -10 "$TMP/$name.err"; fail=1; return; fi
  echo "exit 0; stdout:"; head -12 "$TMP/$name.out" | sed "s/^/  /"
}
run_one "$DIR/references/seed7/prg/hello.sd7"
run_one "$DIR/references/seed7/prg/fib.sd7"
run_one "$DIR/references/TheAlgorithms-Seed7/sorts/bubble_sort.sd7"
rm -rf "$TMP"
exit $fail
