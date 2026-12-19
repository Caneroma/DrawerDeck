#!/bin/sh
# Runs inside the Debian 12 container as root, started by scripts/verify-windows-wine.sh.
# Mounts: /dist (folder holding the exe, read-only), /verify (read-only), /out (writable).
# Environment: DECK_WINE_EXE (exe path inside the container), DECK_WINE_PORT.
# Prints RESULT|windows-wine|STATUS|reason and LOG|... lines.
set -u

VERIFY_DIR=/verify
WORK=/work
TESTER=tester
DISPLAY_NUM=:99
PORT=${DECK_WINE_PORT:-47781}
EXE=${DECK_WINE_EXE:?DECK_WINE_EXE is not set}
SLUG=${DECK_WINE_SLUG:-debian-12}
SHOT=/out/windows-wine-$SLUG.png
DECK_MATRIX_FAMILY=apt
TUID=""
TGID=""
THOME=""
export DEBIAN_FRONTEND=noninteractive TZ=Etc/UTC

. "$VERIFY_DIR/lib.sh"
. "$VERIFY_DIR/packages.sh"

mkdir -p "$WORK"

# as_tester CMD...: runs CMD as the unprivileged test user with a clean environment.
as_tester() {
    setpriv --reuid="$TUID" --regid="$TGID" --clear-groups \
        env -i HOME="$THOME" USER="$TESTER" PATH="$SAFE_PATH" TMPDIR=/tmp "$@"
}

finish_fail() {
    result windows-wine FAIL "$1"
    exit 0
}

echo "NOTE: Wine is not Windows; this does not verify Windows behaviour."
log "exe: $EXE; port: 127.0.0.1:$PORT"

if ! pkg_update >"$WORK/apt-update.log" 2>&1; then
    log_tail "$WORK/apt-update.log" 15
    finish_fail "apt-get update failed"
fi
# shellcheck disable=SC2046
if ! pkg_install_retry $(pkgs_wine) >"$WORK/apt-install.log" 2>&1; then
    log_tail "$WORK/apt-install.log" 20
    finish_fail "wine64 and the display packages did not install"
fi
# Debian 12 ships wine64 and wineserver64 under /usr/lib/wine with no PATH entry.
WINE_BIN=$(command -v wine64 || command -v wine || true)
WINESERVER_BIN=$(command -v wineserver || true)
if [ -z "$WINE_BIN" ] && [ -x /usr/lib/wine/wine64 ]; then
    WINE_BIN=/usr/lib/wine/wine64
fi
if [ -z "$WINESERVER_BIN" ] && [ -x /usr/lib/wine/wineserver64 ]; then
    WINESERVER_BIN=/usr/lib/wine/wineserver64
fi
if [ -z "$WINE_BIN" ] || [ -z "$WINESERVER_BIN" ]; then
    finish_fail "no wine64 or wineserver binary after install"
fi
log "wine: $WINE_BIN ($("$WINE_BIN" --version 2>/dev/null || echo unknown version))"

if ! id -u "$TESTER" >/dev/null 2>&1; then
    useradd -m -s /bin/sh "$TESTER" || finish_fail "could not create the test user"
fi
TUID=$(id -u "$TESTER")
TGID=$(id -g "$TESTER")
THOME=$(getent passwd "$TESTER" | cut -d: -f6)

start_app "$WORK/xvfb.log" Xvfb "$DISPLAY_NUM" -screen 0 1280x1024x24 -ac +extension GLX -nolisten tcp
xpid=$LAST_PID
i=0
ready=0
while [ "$i" -lt 40 ]; do
    if DISPLAY=$DISPLAY_NUM xwininfo -root >/dev/null 2>&1; then
        ready=1
        break
    fi
    alive "$xpid" || break
    sleep 0.5
    i=$((i + 1))
done
if [ "$ready" != 1 ]; then
    log_tail "$WORK/xvfb.log" 10
    finish_fail "Xvfb did not start on $DISPLAY_NUM"
fi

PREFIX="$THOME/wineprefix"
rm -rf "$PREFIX"
mkdir -p "$PREFIX"
chown "$TUID:$TGID" "$PREFIX"
WINE_ENV="WINEPREFIX=$PREFIX WINEDLLOVERRIDES=mscoree,mshtml= WINEDEBUG=-all DISPLAY=$DISPLAY_NUM"
# shellcheck disable=SC2086
as_tester env $WINE_ENV timeout 900 "$WINE_BIN" wineboot --init >"$WORK/wine-init.log" 2>&1
init_rc=$?
# shellcheck disable=SC2086
as_tester env $WINE_ENV timeout 120 "$WINESERVER_BIN" -w >>"$WORK/wine-init.log" 2>&1 || true
log "wine prefix initialised with exit status $init_rc"
if [ "$init_rc" -ne 0 ]; then
    log_tail "$WORK/wine-init.log" 20
fi

DATA_UNIX="$THOME/deck-data"
rm -rf "$DATA_UNIX"
mkdir -p "$DATA_UNIX"
chown "$TUID:$TGID" "$DATA_UNIX"
DATA_WIN="Z:$(printf '%s' "$DATA_UNIX" | tr '/' '\\')"

start=$(date +%s)
start_app "$WORK/wine-app.log" setpriv --reuid="$TUID" --regid="$TGID" --clear-groups \
    env -i HOME="$THOME" USER="$TESTER" PATH="$SAFE_PATH" TMPDIR=/tmp \
    WINEPREFIX="$PREFIX" WINEDLLOVERRIDES="mscoree,mshtml=" WINEDEBUG=err+all DISPLAY="$DISPLAY_NUM" \
    "$WINE_BIN" "$EXE" --dev --data-dir "$DATA_WIN" --bind "127.0.0.1:$PORT"
pid=$LAST_PID

reason=""
if ! wait_port "$PORT" "$pid" 60; then
    if alive "$pid"; then
        reason="nothing listening on 127.0.0.1:$PORT within 60s"
    else
        wait "$pid" 2>/dev/null
        reason="the Wine process exited with status $? before listening on 127.0.0.1:$PORT"
    fi
fi
if [ -z "$reason" ]; then
    sleep_until "$start" 10
    alive "$pid" || reason="the Wine process exited before 10s"
fi
wid=""
if [ -z "$reason" ]; then
    wid=$(wait_window "$DISPLAY_NUM" "Deck Host" 15 || true)
    if [ -z "$wid" ]; then
        log "no X11 window titled \"Deck Host\" was found (informational)"
    else
        log "X11 window titled \"Deck Host\" found: $wid (informational)"
    fi
    if ! take_screenshot "$DISPLAY_NUM" "$wid" "$SHOT" || [ ! -s "$SHOT" ]; then
        reason="screenshot was not written to /out"
    fi
fi

# shellcheck disable=SC2086
as_tester env $WINE_ENV timeout 60 "$WINESERVER_BIN" -k >/dev/null 2>&1 || true
stop_app "$pid"
stop_app "$xpid"

if [ -n "$reason" ]; then
    log_tail "$WORK/wine-app.log" 30
    log_tail "$DATA_UNIX/deck-desktop.log" 30
    result windows-wine FAIL "$reason"
else
    result windows-wine PASS "listening on 127.0.0.1:$PORT and alive at 10s under Wine ($SLUG, wine64, Xvfb, software GL); screenshot windows-wine-$SLUG.png"
fi
exit 0
