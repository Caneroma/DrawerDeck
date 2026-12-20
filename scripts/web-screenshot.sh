#!/usr/bin/env bash
# Headless screenshots of the web client, run inside Docker only. The container serves
# web/public over plain http (python3, no Node) and opens index.html?mock=1#/<route> with
# Chromium once per route and size. Routes: the six pages, settings, pair (?mockState=unpaired),
# offline (?mockState=offline) and real (no mock: the real store with nothing paired).
#
# Usage: scripts/web-screenshot.sh [--routes "usage system"] [--sizes "390x844"] [--prefix w3]
# Output: .superpowers/sdd/2026-12-20-web-client-fixes-release/shots/<prefix>-<route>-<WxH>.png
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ROUTES="usage system macros media keyboard touchpad settings pair offline real"
SIZES="390x844 844x390 820x1180 1280x800"
PREFIX="w3"
OUT="$ROOT/.superpowers/sdd/2026-12-20-web-client-fixes-release/shots"
IMAGE="open-deck-web-shots:debian12"

while [ $# -gt 0 ]; do
  case "$1" in
    --routes) ROUTES="$2"; shift 2 ;;
    --sizes) SIZES="$2"; shift 2 ;;
    --prefix) PREFIX="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

unset DISPLAY WAYLAND_DISPLAY

command -v docker >/dev/null 2>&1 || { echo "docker is required" >&2; exit 1; }

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  docker build -t "$IMAGE" - <<'DOCKERFILE'
FROM debian:12
RUN apt-get update \
 && apt-get install -y --no-install-recommends chromium python3 fonts-dejavu-core ca-certificates \
 && rm -rf /var/lib/apt/lists/*
DOCKERFILE
fi

mkdir -p "$OUT"

INNER='
set -eu
rm -rf /srv && mkdir -p /srv && cp -r /site/. /srv/
python3 -m http.server 8080 --bind 127.0.0.1 --directory /srv >/tmp/http.log 2>&1 &
server=$!
trap "kill $server 2>/dev/null || true" EXIT
sleep 1
failures=0
for route in $ROUTES; do
  for size in $SIZES; do
    width=${size%x*}
    height=${size#*x}
    if [ "$route" = "pair" ]; then
      url="http://127.0.0.1:8080/index.html?mock=1&mockState=unpaired#/usage"
    elif [ "$route" = "real" ]; then
      # The real core store (no mock). Nothing is paired, so the pairing screen shows.
      url="http://127.0.0.1:8080/index.html#/usage"
    elif [ "$route" = "offline" ]; then
      url="http://127.0.0.1:8080/index.html?mock=1&mockState=offline#/usage"
    else
      url="http://127.0.0.1:8080/index.html?mock=1#/$route"
    fi
    if ! chromium --headless --no-sandbox --disable-gpu --hide-scrollbars \
        --user-data-dir=/tmp/profile --window-size="$width,$height" \
        --enable-logging=stderr --v=0 \
        --virtual-time-budget=4000 --screenshot="/out/$PREFIX-$route-$size.png" "$url" \
        >/tmp/chromium.log 2>&1; then
      echo "chromium failed: $route $size" >&2
      failures=$((failures + 1))
    fi
    # Console errors from the page (Chromium logs them as CONSOLE lines).
    if grep -E ":(ERROR|WARNING):CONSOLE|Uncaught|Failed to load" /tmp/chromium.log >/tmp/console.txt 2>/dev/null && [ -s /tmp/console.txt ]; then
      echo "console for $route $size:" >&2
      head -5 /tmp/console.txt >&2
      failures=$((failures + 1))
    fi
    rm -rf /tmp/profile
  done
done
echo "screenshots written: $(ls /out | grep -c "^$PREFIX-") failures: $failures"
[ "$failures" -eq 0 ]
'

docker run --rm --network none \
  -v "$ROOT/web/public:/site:ro" \
  -v "$OUT:/out" \
  -e ROUTES="$ROUTES" -e SIZES="$SIZES" -e PREFIX="$PREFIX" \
  "$IMAGE" sh -c "$INNER"
