#!/usr/bin/env bash
# Dedicated quine check for TheAlgorithms-Seed7/other/quine.sd7 (stdout must equal source bytes).
set -u
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ALG="$DIR/references/TheAlgorithms-Seed7"
TMP="$(mktemp -d)"; trap "rm -rf \"$TMP\"" EXIT
"$DIR/rs7c" build "$ALG/other/quine.sd7" -o "$TMP/quine" -I "$ALG/lib" --cache-dir "$TMP/cache" >/dev/null 2>"$TMP/build.err" || { echo "BUILD FAIL"; tail -10 "$TMP/build.err"; exit 1; }
timeout 10 "$TMP/quine" > "$TMP/out.txt"
if cmp -s "$TMP/out.txt" "$ALG/other/quine.sd7"; then echo "PASS quine (byte-identical, $(wc -c < "$TMP/out.txt") bytes)"; else echo "FAIL quine"; exit 1; fi
