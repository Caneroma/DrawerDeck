#!/bin/sh
# Runs inside the Wine container as root, started by scripts/verify-windows-wine.sh.
# An update from the 0.1.x installer (DeckHost-Setup.exe) to this build's installer
# (DrawerDeck-Setup.exe), both silent (/S), run twice in one Wine prefix: once with the
# start-at-sign-in value present before the update (the box was ticked) and once without.
# Files, Start Menu entries and registry values are read after each step.
# Mounts: /old (the v0.1.2 release files, read-only), /dist (dist/windows, read-only),
# /verify (read-only), /out (writable).
# Environment: DECK_MATRIX_FAMILY (apt or pacman), DECK_UP_SLUG (a label), DECK_WINE_PORT (unused).
# Prints RESULT|upgrade-windows|STATUS|reason and LOG|... lines.
# Wine is not Windows: this checks what the installers write under Wine, not Windows behaviour.
set -u

VERIFY_DIR=/verify
WORK=/work
TESTER=tester
DISPLAY_NUM=:98
SLUG=${DECK_UP_SLUG:-debian-12}
DECK_MATRIX_FAMILY=${DECK_MATRIX_FAMILY:-apt}
TUID=""
TGID=""
THOME=""
export DEBIAN_FRONTEND=noninteractive TZ=Etc/UTC

. "$VERIFY_DIR/lib.sh"
. "$VERIFY_DIR/packages.sh"

mkdir -p "$WORK"
fails=""

as_tester() {
    setpriv --reuid="$TUID" --regid="$TGID" --clear-groups \
        env -i HOME="$THOME" USER="$TESTER" PATH="$SAFE_PATH" TMPDIR=/tmp "$@"
}

finish_fail() {
    result upgrade-windows FAIL "not run: $1"
    exit 0
}

echo "NOTE: Wine is not Windows; this checks what the installers write under Wine."

if ! pkg_update >"$WORK/pkg-update.log" 2>&1; then
    log_tail "$WORK/pkg-update.log" 15
    finish_fail "package index update failed"
fi
# shellcheck disable=SC2046
if ! pkg_install_retry $(pkgs_wine) >"$WORK/pkg-install.log" 2>&1; then
    log_tail "$WORK/pkg-install.log" 20
    finish_fail "wine and the display packages did not install"
fi
WINE_BIN=$(command -v wine64 || command -v wine || true)
WINESERVER_BIN=$(command -v wineserver || true)
if [ -z "$WINE_BIN" ] && [ -x /usr/lib/wine/wine64 ]; then
    WINE_BIN=/usr/lib/wine/wine64
fi
if [ -z "$WINESERVER_BIN" ] && [ -x /usr/lib/wine/wineserver64 ]; then
    WINESERVER_BIN=/usr/lib/wine/wineserver64
fi
if [ -z "$WINE_BIN" ] || [ -z "$WINESERVER_BIN" ]; then
    finish_fail "no wine or wineserver binary after install"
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
sleep 2
alive "$xpid" || finish_fail "Xvfb did not start on $DISPLAY_NUM"

PREFIX="$THOME/wineprefix"
rm -rf "$PREFIX"
mkdir -p "$PREFIX"
chown "$TUID:$TGID" "$PREFIX"
WINE_ENV="WINEPREFIX=$PREFIX WINEDLLOVERRIDES=mscoree,mshtml= WINEDEBUG=-all DISPLAY=$DISPLAY_NUM"

wine_timeout() {
    t=$1
    shift
    # shellcheck disable=SC2086
    as_tester env $WINE_ENV timeout "$t" "$WINE_BIN" "$@"
}
wine_wait() {
    # shellcheck disable=SC2086
    as_tester env $WINE_ENV timeout 120 "$WINESERVER_BIN" -w >/dev/null 2>&1 || true
}

# shellcheck disable=SC2086
as_tester env $WINE_ENV timeout 900 "$WINE_BIN" wineboot --init >"$WORK/wine-init.log" 2>&1
init_rc=$?
wine_wait
log "wine prefix initialised with exit status $init_rc"
[ "$init_rc" -eq 0 ] || { log_tail "$WORK/wine-init.log" 20; finish_fail "wineboot --init exited with status $init_rc"; }

USER_DIR="$PREFIX/drive_c/users/$TESTER"
APP_DIR="$USER_DIR/AppData/Local/Programs/Deck Host"
START="$USER_DIR/AppData/Roaming/Microsoft/Windows/Start Menu/Programs"
OLD_SM="$START/Open Deck"
NEW_SM="$START/DrawerDeck"
RUN_KEY='HKCU\Software\Microsoft\Windows\CurrentVersion\Run'
UNINST_KEY='HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\DeckHost'
WIN_APP_DIR='C:\users\tester\AppData\Local\Programs\Deck Host'
DATA_DIR="$USER_DIR/AppData/Local/deck"

# snapshot LABEL: logs the files and the registry values the installers own.
snapshot() {
    log "snapshot $1"
    (cd "$USER_DIR" && find "AppData/Local/Programs" "AppData/Roaming/Microsoft/Windows/Start Menu/Programs" -maxdepth 3 2>/dev/null) \
        | grep -iE 'deck|Open Deck' | while IFS= read -r line; do log "    file: $line"; done
    wine_timeout 60 reg query "$RUN_KEY" /v "Deck Host" 2>/dev/null | grep -i 'REG_' | while IFS= read -r line; do log "    run: $line"; done
    if wine_timeout 60 reg query "$UNINST_KEY" >/dev/null 2>&1; then
        log "    uninstall key: present"
        wine_timeout 60 reg query "$UNINST_KEY" /v DisplayName 2>/dev/null | grep -i 'REG_' | while IFS= read -r line; do log "    $line"; done
    else
        log "    uninstall key: absent"
    fi
}

# stage NAME SOURCE_DIR: copies an installer into the work folder where the tester can run it.
stage() {
    [ -f "$2/$1" ] || { echo "missing $2/$1"; return 1; }
    cp "$2/$1" "$WORK/$1" && chown "$TUID:$TGID" "$WORK/$1"
}

# run_silent FILE: runs an installer with /S and waits for the wine server.
run_silent() {
    wine_timeout 300 "$WORK/$1" /S >"$WORK/wine-$1.log" 2>&1
    rc=$?
    wine_wait
    log "$1 /S exit status $rc"
    return 0
}

# check DESCRIPTION COMMAND...: runs the command; a failure is recorded and the run goes on.
check() {
    desc=$1
    shift
    if "$@" >/dev/null 2>&1; then
        log "ok: $desc"
    else
        log "FAILED: $desc"
        fails="$fails; $desc"
    fi
}
absent() { ! test -e "$1"; }
reg_has() { wine_timeout 60 reg query "$1" /v "$2" 2>/dev/null | grep -q "$3"; }
reg_missing() { ! wine_timeout 60 reg query "$1" /v "$2" >/dev/null 2>&1; }
reg_key_has() { wine_timeout 60 reg query "$1" >/dev/null 2>&1; }
uninstall_key_gone() { ! reg_key_has "$UNINST_KEY"; }
run_value_not_old() { ! wine_timeout 60 reg query "$RUN_KEY" /v "Deck Host" 2>/dev/null | grep -q 'DeckHost.exe'; }

# one_round LABEL SIGN_IN: old install, optional sign-in value, new install over it, uninstall.
one_round() {
    label=$1
    sign_in=$2
    fails=""
    stage DeckHost-Setup.exe /old || { result upgrade-windows FAIL "$label: 0.1.x installer missing"; return; }
    stage DrawerDeck-Setup.exe /dist || { result upgrade-windows FAIL "$label: new installer missing"; return; }

    run_silent DeckHost-Setup.exe
    check "$label: 0.1.x install wrote DeckHost.exe" test -f "$APP_DIR/DeckHost.exe"
    check "$label: 0.1.x install wrote its uninstaller" test -f "$APP_DIR/Uninstall.exe"
    check "$label: 0.1.x install made Open Deck\\Open Deck.lnk" test -f "$OLD_SM/Open Deck.lnk"
    check "$label: 0.1.x install wrote the uninstall key" reg_key_has "$UNINST_KEY"
    if [ "$sign_in" = on ]; then
        # The 0.1.x installer writes this value when its box is ticked; the test sets it the same way.
        wine_timeout 60 reg add "$RUN_KEY" /v "Deck Host" /t REG_SZ /d "\"$WIN_APP_DIR\\DeckHost.exe\" --minimized" /f >/dev/null 2>&1
        wine_wait
    fi
    snapshot "$label before the update"
    mkdir -p "$DATA_DIR" && printf 'dummy data marker, not a secret\n' >"$DATA_DIR/keep-check.txt" && chown -R "$TUID:$TGID" "$DATA_DIR"

    run_silent DrawerDeck-Setup.exe
    check "$label: new install wrote DrawerDeck.exe" test -f "$APP_DIR/DrawerDeck.exe"
    check "$label: new install removed DeckHost.exe" absent "$APP_DIR/DeckHost.exe"
    check "$label: new install wrote Start Menu DrawerDeck\\DrawerDeck.lnk" test -f "$NEW_SM/DrawerDeck.lnk"
    check "$label: old Start Menu folder Open Deck is gone" absent "$OLD_SM"
    check "$label: uninstall key is still there (one entry)" reg_key_has "$UNINST_KEY"
    check "$label: uninstall key names DrawerDeck" reg_has "$UNINST_KEY" DisplayName "DrawerDeck"
    if [ "$sign_in" = on ]; then
        check "$label: sign-in value is kept, pointing to DrawerDeck.exe" reg_has "$RUN_KEY" "Deck Host" "DrawerDeck.exe"
        check "$label: sign-in value no longer names DeckHost.exe" run_value_not_old
    else
        check "$label: no sign-in value was added" reg_missing "$RUN_KEY" "Deck Host"
    fi
    snapshot "$label after the update"

    wine_timeout 300 "$APP_DIR/Uninstall.exe" /S >"$WORK/wine-uninstall-$label.log" 2>&1
    wine_wait
    i=0
    while [ "$i" -lt 120 ]; do
        [ -e "$APP_DIR/DrawerDeck.exe" ] || [ -e "$APP_DIR/Uninstall.exe" ] || break
        sleep 0.5
        i=$((i + 1))
    done
    wine_wait
    check "$label: uninstall removed DrawerDeck.exe and Uninstall.exe" sh -c "! test -e '$APP_DIR/DrawerDeck.exe' && ! test -e '$APP_DIR/Uninstall.exe'"
    check "$label: uninstall removed the Start Menu shortcut" absent "$NEW_SM/DrawerDeck.lnk"
    check "$label: uninstall removed the uninstall key" uninstall_key_gone
    check "$label: uninstall removed the sign-in value" reg_missing "$RUN_KEY" "Deck Host"
    check "$label: uninstall kept the data folder" test -f "$DATA_DIR/keep-check.txt"
    if [ -z "$fails" ]; then
        log "$label: all checks passed"
    else
        log "$label: failed checks:$fails"
    fi
    round_fails="$round_fails$fails"
}

round_fails=""
one_round "sign-in on" on
one_round "sign-in off" off

as_tester env $WINE_ENV timeout 60 "$WINESERVER_BIN" -k >/dev/null 2>&1 || true
stop_app "$xpid"
if [ -z "$round_fails" ]; then
    result upgrade-windows PASS "$SLUG: 0.1.x silent install, then the new silent install over it, with and without the sign-in value, then uninstall; files, Start Menu and registry checked under Wine $("$WINE_BIN" --version 2>/dev/null || echo unknown)"
else
    result upgrade-windows FAIL "$SLUG:$round_fails"
fi
exit 0
