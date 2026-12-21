#!/usr/bin/env bash
# Browser check of the web client against a dev host, run in headless Chromium inside Docker.
#
# What it does:
#   1. builds deck-host and starts it with --dev --auto-approve on a random loopback port and
#      a temp data dir (never ~/.local/share/deck, never port 47653);
#   2. curls the Origin rule (wrong Origin refused, same Origin and no Origin accepted);
#   3. runs scripts/verify-web-driver.mjs in a Node 22 + Chromium container (phase "pair"):
#      pairing through the browser link, usage, system, a macro, media, keyboard, touchpad,
#      theme, full screen, reload, and the screenshot matrix;
#   4. restarts the host with media switched off in layout.toml and runs phase "layout":
#      the page list follows the PC layout, then forget clears the pairing.
# --auto-approve is a dev-only flag (refused without --dev). Production approval is unchanged.
#
# Usage: scripts/verify-web.sh
# Screenshots: WEB_SHOTS_DIR (default .superpowers/sdd/2026-12-20-web-client-fixes-release/shots),
#              written as web-<route>-<WxH>.png.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE="open-deck-web-verify:node22"
SHOTS="${WEB_SHOTS_DIR:-$ROOT/.superpowers/sdd/2026-12-20-web-client-fixes-release/shots}"
ROUTES="home usage system macros media keyboard touchpad settings"
SIZES="390x844 844x390 820x1180 1280x800"

unset DISPLAY WAYLAND_DISPLAY

for tool in docker cargo curl; do
  command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required" >&2; exit 1; }
done

export PATH="$HOME/.cargo/bin:$PATH"
TMP="$(mktemp -d)"
PROFILE="$TMP/profile"
mkdir -p "$PROFILE" "$SHOTS"
PORT=$(( 20000 + RANDOM % 30000 ))
[ "$PORT" -eq 47653 ] && PORT=47654
CDP_PORT=$(( 40000 + RANDOM % 20000 ))
CONTAINER="open-deck-web-verify-$$"
HOST_PID=""
BIN="$ROOT/target/debug/deck-host"
APP="https://127.0.0.1:$PORT"
FAILURES=0

stop_host() {
  if [ -n "$HOST_PID" ] && kill -0 "$HOST_PID" 2>/dev/null; then
    kill "$HOST_PID" 2>/dev/null || true
    wait "$HOST_PID" 2>/dev/null || true
  fi
  HOST_PID=""
}

cleanup() {
  stop_host
  docker rm -f "$CONTAINER" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT

start_host() {
  DISPLAY= WAYLAND_DISPLAY= "$BIN" --dev --auto-approve --data-dir "$TMP/data" \
    --bind "127.0.0.1:$PORT" >"$TMP/host.log" 2>&1 &
  HOST_PID=$!
  for _ in $(seq 1 100); do
    if curl -sk -m 2 "$APP/version.json" >/dev/null 2>&1; then return 0; fi
    kill -0 "$HOST_PID" 2>/dev/null || { cat "$TMP/host.log" >&2; echo "deck-host exited" >&2; exit 1; }
    sleep 0.2
  done
  echo "deck-host did not start on $APP" >&2
  exit 1
}

echo "==> building deck-host (first build can take a while)"
(cd "$ROOT" && cargo build -q -p deck-host)

echo "==> starting dev host on 127.0.0.1:$PORT (temp data dir)"
start_host

# The host prints a browser pairing link (https://<addr>/#pair=<token>…) and an app link
# (deck://pair?...&token=<token>). Both carry the same single-use token; the browser link's
# fragment is never sent to the host. Take the token from whichever appears first.
TOKEN="$(grep -oE '(pair=|token=)[0-9a-f]+' "$TMP/host.log" | head -1 | cut -d= -f2 || true)"
if [ -z "$TOKEN" ]; then
  echo "no pairing token found in the host output" >&2
  exit 1
fi
PAIR_LINK="$APP/#pair=$TOKEN"

echo "==> Origin rule (curl, no browser)"
upgrade() {
  curl -sk -m 3 -o /dev/null -w '%{http_code}' --http1.1 \
    -H 'Connection: Upgrade' -H 'Upgrade: websocket' -H 'Sec-WebSocket-Version: 13' \
    -H 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==' "$@" "$APP/" || true
}
origin_wrong="$(upgrade -H 'Origin: https://evil.example')"
origin_same="$(upgrade -H "Origin: $APP")"
origin_none="$(upgrade)"
echo "CHECK $([ "$origin_wrong" = 403 ] && echo pass || echo fail) wrong Origin refused: HTTP $origin_wrong"
echo "CHECK $([ "$origin_same" = 101 ] && echo pass || echo fail) own Origin accepted: HTTP $origin_same"
echo "CHECK $([ "$origin_none" = 101 ] && echo pass || echo fail) native client (no Origin) accepted: HTTP $origin_none"
[ "$origin_wrong" = 403 ] && [ "$origin_same" = 101 ] && [ "$origin_none" = 101 ] || FAILURES=$((FAILURES + 1))

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "==> building $IMAGE (Node 22 and Chromium, once)"
  docker build -q -t "$IMAGE" - <<'DOCKERFILE' >/dev/null
FROM node:22-bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends chromium fonts-dejavu-core ca-certificates \
 && rm -rf /var/lib/apt/lists/*
DOCKERFILE
fi

INNER='
chromium --headless=new --no-sandbox --disable-gpu --hide-scrollbars \
  --ignore-certificate-errors --remote-debugging-address=127.0.0.1 \
  --remote-debugging-port="$CDP_PORT" --user-data-dir=/profile \
  --no-first-run --disable-extensions about:blank >/tmp/chromium.log 2>&1 &
chrome=$!
status=0
node /driver/verify-web-driver.mjs || status=$?
kill "$chrome" 2>/dev/null || true
wait "$chrome" 2>/dev/null || true
exit "$status"
'

run_driver() {
  local phase="$1" pair="$2"
  docker run --rm --name "$CONTAINER" --network host --user "$(id -u):$(id -g)" \
    -e HOME=/tmp -e CDP_PORT="$CDP_PORT" -e APP_URL="$APP" -e PAIR_URL="$pair" \
    -e PHASE="$phase" -e SHOT_DIR=/out -e SIZES="$SIZES" -e ROUTES="$ROUTES" \
    -v "$ROOT/scripts/verify-web-driver.mjs:/driver/verify-web-driver.mjs:ro" \
    -v "$PROFILE:/profile" -v "$SHOTS:/out" \
    "$IMAGE" sh -c "$INNER"
}

echo "==> phase pair: browser pairing, pages, input, theme, full screen, screenshots"
run_driver pair "$PAIR_LINK" || FAILURES=$((FAILURES + 1))

echo "==> restarting the host with the media page switched off in layout.toml"
stop_host
printf 'revision = 2\n\n' >"$TMP/data/layout.toml"
for page in usage system macros media keyboard touchpad; do
  enabled=true
  [ "$page" = media ] && enabled=false
  printf '[[pages]]\nid = "%s"\nenabled = %s\n\n' "$page" "$enabled" >>"$TMP/data/layout.toml"
done
start_host

echo "==> phase layout: the page list follows the PC, then forget"
run_driver layout "" || FAILURES=$((FAILURES + 1))

if [ "$FAILURES" -eq 0 ]; then
  echo "==> web verification finished: all checks passed (see CHECK lines above)"
else
  echo "==> web verification finished with $FAILURES failing group(s)" >&2
  exit 1
fi
