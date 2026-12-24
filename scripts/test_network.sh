#!/usr/bin/env bash
# Integration test for the four network programs of TheAlgorithms-Seed7 using local fixtures.
set -u
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RS7C="$DIR/rs7c"
ALG="$DIR/references/TheAlgorithms-Seed7"
TMP="$(mktemp -d)"
cleanup() { [ -n "${HTTP_PID:-}" ] && kill "$HTTP_PID" 2>/dev/null; wait 2>/dev/null; rm -rf "$TMP"; }
trap cleanup EXIT
fail=0
note() { echo "--- $*"; }
build() { # src out
  "$RS7C" build "$1" -o "$2" -I "$ALG/lib" --cache-dir "$TMP/cache" >/dev/null 2>"$2.build.err" || { echo "BUILD FAIL $1"; tail -5 "$2.build.err"; fail=1; return 1; }
}
free_port() { python3 -c "import socket; s=socket.socket(); s.bind((\"127.0.0.1\",0)); print(s.getsockname()[1]); s.close()"; }
PORT="$(free_port)"
HTTP_PORT="$(free_port)"

note "compile network programs"
build "$ALG/file_transfer/send_file.sd7" "$TMP/send_file"
build "$ALG/file_transfer/receive_file.sd7" "$TMP/receive_file"
build "$ALG/web_programming/crawl_google_results.sd7" "$TMP/crawl"
build "$ALG/web_programming/instagram_video.sd7" "$TMP/insta"

if [ "$fail" -eq 0 ]; then
  note "TCP send_file -> receive_file (port $PORT)"
  printf "hello over tcp\nline2\n" > "$TMP/payload.txt"
  ( cd "$TMP"; exec timeout 20 ./send_file payload.txt "$PORT" 1 > sender.out 2>&1 ) &
  SENDER_PID=$!
  sleep 1
  ( cd "$TMP" && timeout 20 ./receive_file 127.0.0.1 "$PORT" got.txt > recv.out 2>&1 ); rrc=$?
  sleep 0.5
  if [ $rrc -eq 0 ] && cmp -s "$TMP/payload.txt" "$TMP/got.txt" && grep -q "Done sending" "$TMP/sender.out" && grep -q "Successfully received the file" "$TMP/recv.out"; then
    echo "PASS tcp_file_transfer"
  else echo "FAIL tcp_file_transfer rc=$rrc"; cat "$TMP/sender.out" "$TMP/recv.out" 2>/dev/null; fail=1; fi

  note "HTTP crawl + resolver/download fixtures (port $HTTP_PORT)"
  ( cd "$TMP"; exec timeout 30 python3 "$DIR/scripts/net_fixture.py" "$HTTP_PORT" > server.log 2>&1 ) &
  HTTP_PID=$!
  sleep 0.7
  ( cd "$TMP" && timeout 10 ./crawl "seed7" "http://127.0.0.1:$HTTP_PORT/search?q=" > crawl.out 2>&1 ); crc=$?
  if [ $crc -eq 0 ] && grep -q "^/maps/place/abc$" "$TMP/crawl.out" && grep -q "^https://google.com/url?q=seed7$" "$TMP/crawl.out"; then
    echo "PASS crawl_google_results"
  else echo "FAIL crawl_google_results rc=$crc"; cat "$TMP/crawl.out" "$TMP/server.log" 2>/dev/null; fail=1; fi
  ( cd "$TMP" && timeout 10 ./insta "http://127.0.0.1:$HTTP_PORT/blob" "http://127.0.0.1:$HTTP_PORT/resolve?u=" "downloaded.mp4" > insta.out 2>&1 ); irc=$?
  if [ $irc -eq 0 ] && grep -qx "FAKEVIDEO-BYTES-1234567890" "$TMP/downloaded.mp4" && grep -q "Done. Video saved to disk as downloaded.mp4." "$TMP/insta.out"; then
    echo "PASS instagram_video"
  else echo "FAIL instagram_video rc=$irc"; cat "$TMP/insta.out"; fail=1; fi
fi
exit $fail
