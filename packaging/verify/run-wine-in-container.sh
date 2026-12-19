#!/bin/sh
# Runs inside the container as root, started by scripts/verify-windows-wine.sh.
# Mounts: /dist (folder holding DeckHost.exe and DeckHost-Setup.exe, read-only),
# /verify (read-only), /out (writable).
# Environment: DECK_WINE_EXE (exe path inside the container), DECK_WINE_SETUP (installer
# file name inside /dist), DECK_WINE_PORT, DECK_WINE_SLUG, DECK_MATRIX_FAMILY (apt or pacman).
# Prints RESULT|windows-wine|... for the exe smoke and RESULT|windows-wine-installer|... for
# the silent install and uninstall round trip, then LOG|... lines.
set -u

VERIFY_DIR=/verify
WORK=/work
TESTER=tester
DISPLAY_NUM=:99
PORT=${DECK_WINE_PORT:-47781}
EXE=${DECK_WINE_EXE:?DECK_WINE_EXE is not set}
SETUP_NAME=${DECK_WINE_SETUP:-DeckHost-Setup.exe}
SLUG=${DECK_WINE_SLUG:-debian-12}
SHOT=/out/windows-wine-$SLUG.png
DECK_MATRIX_FAMILY=${DECK_MATRIX_FAMILY:-apt}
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
    result windows-wine-installer FAIL "not run: $1"
    exit 0
}

echo "NOTE: Wine is not Windows; this does not verify Windows behaviour."
log "exe: $EXE; installer: /dist/$SETUP_NAME; port: 127.0.0.1:$PORT; family: $DECK_MATRIX_FAMILY"

if ! pkg_update >"$WORK/pkg-update.log" 2>&1; then
    log_tail "$WORK/pkg-update.log" 15
    finish_fail "package index update failed"
fi
# shellcheck disable=SC2046
if ! pkg_install_retry $(pkgs_wine) >"$WORK/pkg-install.log" 2>&1; then
    log_tail "$WORK/pkg-install.log" 20
    finish_fail "wine and the display packages did not install"
fi
# Debian 12 ships wine64 and wineserver64 under /usr/lib/wine with no PATH entry.
# Arch ships wine and wineserver on the PATH.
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

# wine_timeout SECONDS ARGS...: runs the Wine binary as the test user in the throwaway prefix.
wine_timeout() {
    t=$1
    shift
    # shellcheck disable=SC2086
    as_tester env $WINE_ENV timeout "$t" "$WINE_BIN" "$@"
}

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

# ---- Phase 1: exe smoke run -------------------------------------------------
exe_reason=""
if [ "$init_rc" -ne 0 ]; then
    exe_reason="wineboot --init exited with status $init_rc"
else
    start=$(date +%s)
    start_app "$WORK/wine-app.log" setpriv --reuid="$TUID" --regid="$TGID" --clear-groups \
        env -i HOME="$THOME" USER="$TESTER" PATH="$SAFE_PATH" TMPDIR=/tmp \
        WINEPREFIX="$PREFIX" WINEDLLOVERRIDES="mscoree,mshtml=" WINEDEBUG=err+all DISPLAY="$DISPLAY_NUM" \
        "$WINE_BIN" "$EXE" --dev --data-dir "$DATA_WIN" --bind "127.0.0.1:$PORT"
    pid=$LAST_PID

    if ! wait_port "$PORT" "$pid" 60; then
        if alive "$pid"; then
            exe_reason="nothing listening on 127.0.0.1:$PORT within 60s"
        else
            wait "$pid" 2>/dev/null
            exe_reason="the Wine process exited with status $? before listening on 127.0.0.1:$PORT"
        fi
    fi
    if [ -z "$exe_reason" ]; then
        sleep_until "$start" 10
        alive "$pid" || exe_reason="the Wine process exited before 10s"
    fi
    wid=""
    if [ -z "$exe_reason" ]; then
        wid=$(wait_window "$DISPLAY_NUM" "Open Deck Host" 15 || true)
        if [ -z "$wid" ]; then
            log "no X11 window titled \"Open Deck Host\" was found (informational)"
        else
            log "X11 window titled \"Open Deck Host\" found: $wid (informational)"
        fi
        if ! take_screenshot "$DISPLAY_NUM" "$wid" "$SHOT" || [ ! -s "$SHOT" ]; then
            exe_reason="screenshot was not written to /out"
        fi
    fi

    as_tester env $WINE_ENV timeout 60 "$WINESERVER_BIN" -k >/dev/null 2>&1 || true
    stop_app "$pid"
    if [ -n "$exe_reason" ]; then
        log_tail "$WORK/wine-app.log" 30
        log_tail "$DATA_UNIX/deck-desktop.log" 30
    fi
fi

WINE_VERSION=$("$WINE_BIN" --version 2>/dev/null || echo unknown)
if [ -n "$exe_reason" ]; then
    result windows-wine FAIL "$exe_reason"
else
    result windows-wine PASS "listening on 127.0.0.1:$PORT and alive at 10s under Wine ($SLUG, $WINE_VERSION, Xvfb, software GL); screenshot windows-wine-$SLUG.png"
fi

# ---- Phase 2: silent installer round trip ------------------------------------
# Runs /S install, checks the per-user files and registry, then /S uninstall, and checks
# that the uninstaller removed them while keeping the data directory.
installer_run() {
    ins_reason=""
    ins_checks=""
    ins_user_dir="$PREFIX/drive_c/users/$TESTER"
    ins_app_dir="$ins_user_dir/AppData/Local/Programs/Deck Host"
    ins_app_exe="$ins_app_dir/DeckHost.exe"
    ins_uninst="$ins_app_dir/Uninstall.exe"
    ins_lnk="$ins_user_dir/AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Open Deck Host/Open Deck Host.lnk"
    ins_key='HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\DeckHost'
    ins_run='HKCU\Software\Microsoft\Windows\CurrentVersion\Run'
    ins_data="$ins_user_dir/AppData/Local/deck"

    if [ ! -f "/dist/$SETUP_NAME" ]; then
        result windows-wine-installer FAIL "$SETUP_NAME was not found next to the exe in dist/windows"
        return
    fi
    cp "/dist/$SETUP_NAME" "$WORK/$SETUP_NAME"
    chown "$TUID:$TGID" "$WORK/$SETUP_NAME"

    wine_timeout 300 "$WORK/$SETUP_NAME" /S >"$WORK/wine-setup.log" 2>&1
    setup_rc=$?
    as_tester env $WINE_ENV timeout 120 "$WINESERVER_BIN" -w >/dev/null 2>&1 || true
    log "installer /S exit status $setup_rc"
    if [ "$setup_rc" -ne 0 ]; then
        log_tail "$WORK/wine-setup.log" 20
        ins_reason="silent install exited with status $setup_rc"
    fi

    if [ -z "$ins_reason" ]; then
        for f in "$ins_app_exe" "$ins_uninst" "$ins_lnk"; do
            if [ ! -f "$f" ]; then
                ins_reason="after install, missing: $f"
                break
            fi
        done
    fi
    if [ -z "$ins_reason" ]; then
        if wine_timeout 60 reg query "$ins_key" >/dev/null 2>&1; then
            ins_checks="$ins_checks uninstall key present;"
        else
            ins_reason="after install, the HKCU uninstall key is missing"
        fi
    fi
    if [ -z "$ins_reason" ]; then
        # The Run checkbox is unchecked by default, so a silent install must not add autostart.
        if wine_timeout 60 reg query "$ins_run" /v "Deck Host" >/dev/null 2>&1; then
            ins_reason="silent install wrote the Run value without the checkbox"
        else
            ins_checks="$ins_checks no Run value;"
        fi
    fi

    if [ -z "$ins_reason" ]; then
        mkdir -p "$ins_data"
        printf 'dummy data marker, not a secret\n' >"$ins_data/keep-check.txt"
        chown -R "$TUID:$TGID" "$ins_data"
        wine_timeout 300 "$ins_uninst" /S >"$WORK/wine-uninstall.log" 2>&1
        uninst_rc=$?
        log "uninstaller /S exit status $uninst_rc (the uninstaller may finish after it returns)"
        i=0
        while [ "$i" -lt 120 ]; do
            if [ ! -e "$ins_app_exe" ] && [ ! -e "$ins_uninst" ]; then
                break
            fi
            sleep 0.5
            i=$((i + 1))
        done
        as_tester env $WINE_ENV timeout 120 "$WINESERVER_BIN" -w >/dev/null 2>&1 || true
        if [ -e "$ins_app_exe" ] || [ -e "$ins_uninst" ]; then
            ins_reason="uninstaller left $ins_app_exe or Uninstall.exe in place"
        fi
    fi
    if [ -z "$ins_reason" ]; then
        if [ -e "$ins_lnk" ]; then
            ins_reason="uninstaller left the Start Menu shortcut"
        elif wine_timeout 60 reg query "$ins_key" >/dev/null 2>&1; then
            ins_reason="uninstaller left the HKCU uninstall key"
        elif [ ! -f "$ins_data/keep-check.txt" ]; then
            ins_reason="uninstaller removed the user data directory"
        else
            ins_checks="$ins_checks uninstall removed files, shortcut and key; data directory kept;"
        fi
    fi

    if [ -n "$ins_reason" ]; then
        log_tail "$WORK/wine-setup.log" 20
        result windows-wine-installer FAIL "$ins_reason"
    else
        result windows-wine-installer PASS "silent /S install and uninstall under Wine ($SLUG, $WINE_VERSION):$ins_checks Wine is not Windows"
    fi
}

if [ "$init_rc" -ne 0 ]; then
    result windows-wine-installer FAIL "not run: wineboot --init exited with status $init_rc"
else
    installer_run
fi

as_tester env $WINE_ENV timeout 60 "$WINESERVER_BIN" -k >/dev/null 2>&1 || true
stop_app "$xpid"
exit 0
