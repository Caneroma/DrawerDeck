#!/usr/bin/env bash
# Browser check of the web client against a dev host, run in headless Chromium inside Docker.
#
# What it does:
#   1. builds deck-host and starts it with --dev --auto-approve on a random loopback port and
#      a temp data dir (never ~/.local/share/deck, never port 47653);
#   2. curls the Origin rule (wrong Origin refused, same Origin and no Origin accepted);
#   3. runs scripts/verify-web-driver.mjs in a Node 22 + Chromium container, one browser session:
#      it pairs the browser through its link, presses a button, turns the volume by the keys, reads the PC
#      page and opens every page at every size; then the host is stopped (this script does it on a file the
#      driver writes) and the box that says the PC does not answer must show; then the host is started again
#      on the same data dir and the page must come back; Disconnect shows the connect page, a used link says
#      so, and Scan code shows its page.
# --auto-approve is a dev-only flag (refused without --dev). Production approval is unchanged.
#
# Usage: scripts/verify-web.sh
# Screenshots: WEB_SHOTS_DIR (default .superpowers/sdd/2026-12-20-web-client-fixes-release/shots),
#              written as web-<page>-<WxH>.png.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE="open-deck-web-verify:node22"
SHOTS="${WEB_SHOTS_DIR:-$ROOT/.superpowers/sdd/2026-12-20-web-client-fixes-release/shots}"
SIZES="412x785 785x360 800x1180 1280x690"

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

# One button for the browser check: it runs for about a second, so the Deck shows "Done" for it.
mkdir -p "$TMP/data"
cat >"$TMP/data/macros.toml" <<'TOML'
[[macros]]
id = "wait_one_second"
label = "Wait One Second"
group = "Dev"
icon = ">_"
color = "#5EEAD4"
confirm = false
command = "sh"
args = ["-c", "sleep 1; echo done"]
timeout_secs = 10
TOML

# A fixed PC name, so that the pictures never show the name of the machine that runs the check.
printf '[host]\nname = "DrawerDeck demo"\n' >"$TMP/data/config.toml"

echo "==> starting dev host on 127.0.0.1:$PORT (temp data dir)"
start_host

# The host prints a browser pairing link (https://<addr>/#pair=<token>…). The browser link's
# fragment is never sent to the host. Take the token from the pairing link.
TOKEN="$(grep -oE 'pair=[0-9a-f]+' "$TMP/host.log" | head -1 | cut -d= -f2 || true)"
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

# One browser session for all stages. The driver asks for the host to stop and start by writing files in
# CONTROL; this loop does it, because only this script runs deck-host.
CONTROL="$TMP/control"
mkdir -p "$CONTROL"
echo "==> browser stages: pairing and pages, the PC stops (box), the PC starts (page back), Disconnect, used link, Scan code"
docker run --rm --name "$CONTAINER" --network host --user "$(id -u):$(id -g)" \
  -e HOME=/tmp -e CDP_PORT="$CDP_PORT" -e APP_URL="$APP" -e PAIR_URL="$PAIR_LINK" -e USED_LINK="$PAIR_LINK" \
  -e SHOT_DIR=/out -e SIZES="$SIZES" -e CONTROL_DIR=/control \
  -v "$ROOT/scripts/verify-web-driver.mjs:/driver/verify-web-driver.mjs:ro" \
  -v "$PROFILE:/profile" -v "$SHOTS:/out" -v "$CONTROL:/control" \
  "$IMAGE" sh -c "$INNER" &
DRIVER=$!
while kill -0 "$DRIVER" 2>/dev/null; do
  if [ -e "$CONTROL/stop" ] && [ ! -e "$CONTROL/stopped" ]; then
    stop_host
    touch "$CONTROL/stopped"
  fi
  if [ -e "$CONTROL/restart" ] && [ ! -e "$CONTROL/started" ]; then
    start_host
    touch "$CONTROL/started"
  fi
  sleep 0.3
done
wait "$DRIVER" || FAILURES=$((FAILURES + 1))

if [ "$FAILURES" -eq 0 ]; then
  echo "==> web verification finished: all checks passed (see CHECK lines above)"
else
  echo "==> web verification finished with $FAILURES failing group(s)" >&2
  exit 1
fi
