#!/bin/sh
# Runs inside one distro container as root, started by scripts/verify-linux-matrix.sh.
# Mounts: /dist (dist/linux, read-only), /verify (packaging/verify, read-only) and
# /out (.superpowers/matrix, writable for screenshots).
# Prints RESULT|artifact|STATUS|reason lines and LOG|... lines for the host script.
set -u

VERIFY_DIR=/verify
WORK=/work
TESTER=tester
DISPLAY_NUM=:99
ALIVE_SECONDS=8
PORT_WAIT_SECONDS=20
WINDOW_WAIT_SECONDS=15
DEB_NAME=${DECK_MATRIX_DEB:-}
TARBALL_NAME=${DECK_MATRIX_TARBALL:-}
DECK_MATRIX_WAYLAND=${DECK_MATRIX_WAYLAND:-0}
PORT_NEXT=${DECK_MATRIX_PORT_BASE:-47701}
ENV_ERR=""
DEB_ERR=""
WESTON_OK=0
WESTON_ERR=""
TUID=""
TGID=""
THOME=""
RUN_REASON=""
RUN_DETAIL=""

export DEBIAN_FRONTEND=noninteractive TZ=Etc/UTC

. "$VERIFY_DIR/lib.sh"
. "$VERIFY_DIR/packages.sh"

mkdir -p "$WORK"

want() {
    case " $DECK_MATRIX_ARTIFACTS " in
        *" $1 "*) return 0 ;;
    esac
    return 1
}

# as_tester CMD...: runs CMD as the unprivileged test user with a clean environment.
as_tester() {
    setpriv --reuid="$TUID" --regid="$TGID" --clear-groups \
        env -i HOME="$THOME" USER="$TESTER" PATH="$SAFE_PATH" TMPDIR=/tmp "$@"
}

# run_app_check KEY EXE EXTRA_ENV MODE
# Starts EXE as the test user with --dev, a temp data dir and a loopback port.
# MODE x11: needs a window titled "Open Deck Host" on $DISPLAY_NUM and a screenshot.
# MODE wayland: needs a Wayland toplevel titled "Open Deck Host" (WAYLAND_DEBUG output).
# Sets RUN_REASON (empty on success) and RUN_DETAIL. Does not emit RESULT.
run_app_check() {
    key=$1
    exe=$2
    extra=$3
    mode=$4
    RUN_REASON=""
    RUN_DETAIL=""
    shot="/out/${DECK_MATRIX_SLUG}-${key}.png"
    wid=""
    port=$PORT_NEXT
    PORT_NEXT=$((PORT_NEXT + 1))
    data=$(mktemp -d /tmp/deck-data.XXXXXX)
    chown "$TUID:$TGID" "$data"
    applog="$WORK/$key.app.log"

    start=$(date +%s)
    # EXTRA holds NAME=value pairs separated by spaces; no value contains a space.
    # shellcheck disable=SC2086
    start_app "$applog" setpriv --reuid="$TUID" --regid="$TGID" --clear-groups \
        env -i HOME="$THOME" USER="$TESTER" PATH="$SAFE_PATH" TMPDIR=/tmp LIBGL_ALWAYS_SOFTWARE=1 $extra \
        "$exe" --dev --data-dir "$data" --bind "127.0.0.1:$port"
    pid=$LAST_PID

    if ! wait_port "$port" "$pid" "$PORT_WAIT_SECONDS"; then
        if alive "$pid"; then
            RUN_REASON="nothing listening on 127.0.0.1:$port after ${PORT_WAIT_SECONDS}s"
        else
            RUN_REASON="process exited before listening on 127.0.0.1:$port"
        fi
    fi
    if [ -z "$RUN_REASON" ]; then
        sleep_until "$start" "$ALIVE_SECONDS"
        if ! alive "$pid"; then
            RUN_REASON="process exited before ${ALIVE_SECONDS}s"
        fi
    fi
    if [ -z "$RUN_REASON" ] && ! connect_ok "$port"; then
        RUN_REASON="127.0.0.1:$port is listening but refused a TCP connection"
    fi
    if [ -z "$RUN_REASON" ] && [ "$mode" = x11 ]; then
        if ! wid=$(wait_window "$DISPLAY_NUM" "Open Deck Host" "$WINDOW_WAIT_SECONDS"); then
            RUN_REASON="no window titled \"Open Deck Host\" on $DISPLAY_NUM"
        elif ! take_screenshot "$DISPLAY_NUM" "$wid" "$shot" || [ ! -s "$shot" ]; then
            RUN_REASON="screenshot was not written"
        fi
    fi
    if [ -z "$RUN_REASON" ] && [ "$mode" = wayland ]; then
        if ! wait_log "$applog" 'set_title("Open Deck Host")' "$WINDOW_WAIT_SECONDS" "$pid"; then
            RUN_REASON="no Wayland toplevel titled \"Open Deck Host\" (WAYLAND_DEBUG output)"
        fi
    fi

    if [ -z "$RUN_REASON" ]; then
        if [ "$mode" = x11 ]; then
            RUN_DETAIL="alive ${ALIVE_SECONDS}s, listening on 127.0.0.1:$port, window \"Open Deck Host\", screenshot $(basename "$shot")"
        else
            RUN_DETAIL="alive ${ALIVE_SECONDS}s, listening on 127.0.0.1:$port, Wayland toplevel titled \"Open Deck Host\""
        fi
    fi
    stop_app "$pid"
    if [ -n "$RUN_REASON" ]; then
        log_tail "$applog" 15
    fi
    rm -rf "$data"
    [ -z "$RUN_REASON" ]
}

stage_portable() {
    if [ -n "$ENV_ERR" ]; then
        result portable FAIL "$ENV_ERR"
        return
    fi
    missing=$(ldd "$WORK/deck-host" 2>/dev/null | grep 'not found' || true)
    if [ -n "$missing" ]; then
        result portable FAIL "unresolved shared libraries after the desktop runtime install: $(printf '%s' "$missing" | tr '\n' ' ')"
        return
    fi
    if run_app_check portable "$WORK/deck-host" "DISPLAY=$DISPLAY_NUM" x11; then
        result portable PASS "$RUN_DETAIL"
    else
        result portable FAIL "$RUN_REASON"
    fi
}

stage_appimage() {
    if [ -n "$ENV_ERR" ]; then
        result appimage FAIL "$ENV_ERR"
        return
    fi
    if run_app_check appimage "$WORK/DeckHost-x86_64.AppImage" "DISPLAY=$DISPLAY_NUM APPIMAGE_EXTRACT_AND_RUN=1" x11; then
        result appimage PASS "AppRun library check passed (it execs the binary only then), $RUN_DETAIL"
    else
        result appimage FAIL "$RUN_REASON"
    fi
}

stage_deb() {
    if [ "$DECK_MATRIX_FAMILY" != apt ]; then
        result deb SKIPPED "the .deb is for Debian-family images only"
        return
    fi
    if [ -n "$DEB_ERR" ]; then
        result deb FAIL "$DEB_ERR"
        return
    fi
    if [ -n "$ENV_ERR" ]; then
        result deb FAIL "$ENV_ERR"
        return
    fi
    for f in /usr/bin/deck-host /usr/lib/udev/rules.d/70-deck-uinput.rules /usr/lib/modules-load.d/deck-uinput.conf; do
        if [ ! -e "$f" ]; then
            result deb FAIL "installed package lacks $f"
            return
        fi
    done
    if run_app_check deb /usr/bin/deck-host "DISPLAY=$DISPLAY_NUM" x11; then
        result deb PASS "apt-get resolved Depends; udev rule and modules-load file present; $RUN_DETAIL"
    else
        result deb FAIL "$RUN_REASON"
    fi
}

stage_tarball() {
    if [ -n "$ENV_ERR" ]; then
        result tarball FAIL "$ENV_ERR"
        return
    fi
    src="$WORK/tarball-src"
    rm -rf "$src"
    mkdir -p "$src"
    if ! tar -xzf "$WORK/$TARBALL_NAME" -C "$src"; then
        result tarball FAIL "the tarball did not extract"
        return
    fi
    top=$(ls "$src" | head -n 1)
    pfx="$THOME/deck-matrix-prefix"
    rm -rf "$pfx"
    mkdir -p "$pfx"
    chown "$TUID:$TGID" "$pfx"
    if ! as_tester sh "$src/$top/install.sh" --prefix "$pfx" >"$WORK/tarball-install.log" 2>&1; then
        log_tail "$WORK/tarball-install.log" 10
        result tarball FAIL "install.sh exited with an error"
        return
    fi
    for f in "$pfx/bin/deck-host" "$pfx/share/applications/deck-host.desktop" \
        "$pfx/share/icons/hicolor/256x256/apps/deck-host.png"; do
        if [ ! -e "$f" ]; then
            result tarball FAIL "install.sh did not create $f"
            return
        fi
    done
    if ! run_app_check tarball "$pfx/bin/deck-host" "DISPLAY=$DISPLAY_NUM" x11; then
        result tarball FAIL "installed binary: $RUN_REASON"
        rm -rf "$pfx"
        return
    fi
    if ! as_tester sh "$src/$top/uninstall.sh" --prefix "$pfx" >"$WORK/tarball-uninstall.log" 2>&1; then
        result tarball FAIL "uninstall.sh exited with an error"
        rm -rf "$pfx"
        return
    fi
    if [ -e "$pfx/bin/deck-host" ] || [ -e "$pfx/share/applications/deck-host.desktop" ]; then
        result tarball FAIL "uninstall.sh left the binary or menu entry behind"
    else
        result tarball PASS "install.sh and uninstall.sh ran as a non-root user; installed binary $RUN_DETAIL; uninstall removed the binary and menu entry"
    fi
    rm -rf "$pfx"
}

stage_wayland() {
    if [ "$DECK_MATRIX_WAYLAND" != 1 ]; then
        return
    fi
    if [ -n "$ENV_ERR" ]; then
        result portable-wayland SKIPPED "$ENV_ERR"
        return
    fi
    if [ "$WESTON_OK" != 1 ]; then
        result portable-wayland SKIPPED "weston did not install: $WESTON_ERR"
        return
    fi
    xdg="/tmp/deck-xdg-$TUID"
    rm -rf "$xdg"
    mkdir -p "$xdg"
    chown "$TUID:$TGID" "$xdg"
    chmod 0700 "$xdg"
    sock=deck-matrix-wl
    start_app "$WORK/weston.log" setpriv --reuid="$TUID" --regid="$TGID" --clear-groups \
        env -i HOME="$THOME" USER="$TESTER" PATH="$SAFE_PATH" TMPDIR=/tmp XDG_RUNTIME_DIR="$xdg" \
        weston --backend=headless --renderer=pixman --socket="$sock" --idle-time=0
    wpid=$LAST_PID
    i=0
    ready=0
    while [ "$i" -lt 40 ]; do
        if [ -S "$xdg/$sock" ]; then
            ready=1
            break
        fi
        alive "$wpid" || break
        sleep 0.5
        i=$((i + 1))
    done
    if [ "$ready" != 1 ]; then
        log_tail "$WORK/weston.log" 20
        stop_app "$wpid"
        result portable-wayland SKIPPED "headless weston did not create its socket (log lines above)"
        return
    fi
    if run_app_check portable-wayland "$WORK/deck-host" "WAYLAND_DISPLAY=$sock XDG_RUNTIME_DIR=$xdg WAYLAND_DEBUG=1" wayland; then
        result portable-wayland PASS "$RUN_DETAIL (headless weston with pixman, not a desktop)"
    else
        result portable-wayland FAIL "$RUN_REASON"
    fi
    stop_app "$wpid"
}

log "distro $DECK_MATRIX_DISTRO family $DECK_MATRIX_FAMILY; artifacts: $DECK_MATRIX_ARTIFACTS; wayland: $DECK_MATRIX_WAYLAND"
log "os: $(. /etc/os-release 2>/dev/null; printf '%s' "${PRETTY_NAME:-unknown}")"

if ! pkg_update >"$WORK/pkg-update.log" 2>&1; then
    log_tail "$WORK/pkg-update.log" 20
    for a in $DECK_MATRIX_ARTIFACTS; do
        result "$a" FAIL "package index update failed"
    done
    exit 0
fi

for f in deck-host DeckHost-x86_64.AppImage "$DEB_NAME" "$TARBALL_NAME"; do
    if [ -n "$f" ] && [ -f "/dist/$f" ]; then
        cp -p "/dist/$f" "$WORK/$f"
    fi
done

if want portable && command -v ldd >/dev/null 2>&1; then
    bare=$(ldd "$WORK/deck-host" 2>/dev/null | grep 'not found' || true)
    if [ -n "$bare" ]; then
        log "before any install, ldd reports missing: $(printf '%s' "$bare" | tr '\n' ' ')"
    else
        log "before any install, ldd reports no missing libraries"
    fi
fi

# Before any desktop library is installed, the AppImage either reports the missing
# libraries through AppRun (exit 1) or gets as far as the binary. Logged only.
if want appimage && [ -f "$WORK/DeckHost-x86_64.AppImage" ]; then
    mkdir -p "$WORK/probe-tmp"
    probe=$(TMPDIR="$WORK/probe-tmp" APPIMAGE_EXTRACT_AND_RUN=1 timeout 60 "$WORK/DeckHost-x86_64.AppImage" --help 2>&1 </dev/null)
    probe_rc=$?
    if printf '%s' "$probe" | grep -q 'cannot start because a required system library is missing'; then
        log "before any desktop library install, AppRun exit $probe_rc and reports the missing libraries"
    else
        log "before any desktop library install, AppRun exit $probe_rc without the missing-library message"
    fi
fi

# The .deb goes in first so apt resolves its Depends line from the distro repositories.
if want deb && [ "$DECK_MATRIX_FAMILY" = apt ]; then
    if pkg_install_file_retry "$WORK/$DEB_NAME" >"$WORK/deb-install.log" 2>&1; then
        log "apt-get installed $DEB_NAME"
    else
        DEB_ERR="apt-get could not install the .deb and its dependencies"
        log_tail "$WORK/deb-install.log" 20
    fi
fi

# shellcheck disable=SC2046
if ! pkg_install_retry $(pkgs_runtime) >"$WORK/runtime-install.log" 2>&1; then
    ENV_ERR="desktop runtime packages failed to install"
    log_tail "$WORK/runtime-install.log" 20
fi
if [ -z "$ENV_ERR" ]; then
    # shellcheck disable=SC2046
    if ! pkg_install_retry $(pkgs_display) >"$WORK/display-install.log" 2>&1; then
        ENV_ERR="virtual display packages failed to install"
        log_tail "$WORK/display-install.log" 20
    fi
fi
if [ "$DECK_MATRIX_WAYLAND" = 1 ] && [ -z "$ENV_ERR" ]; then
    # shellcheck disable=SC2046
    if pkg_install_retry $(pkgs_weston) >"$WORK/weston-install.log" 2>&1; then
        WESTON_OK=1
    else
        WESTON_ERR="package install failed"
    fi
fi

if [ -z "$ENV_ERR" ]; then
    for tool in Xvfb xwininfo import setpriv setsid ldd tar getent; do
        if ! command -v "$tool" >/dev/null 2>&1; then
            ENV_ERR="required tool not available after install: $tool"
            break
        fi
    done
fi
if [ -z "$ENV_ERR" ]; then
    if ! id -u "$TESTER" >/dev/null 2>&1; then
        useradd -m -s /bin/sh "$TESTER" || ENV_ERR="could not create the test user"
    fi
fi
if [ -z "$ENV_ERR" ]; then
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
        ENV_ERR="Xvfb did not start on $DISPLAY_NUM"
    fi
fi

if want portable; then stage_portable; fi
if want appimage; then stage_appimage; fi
if want deb; then stage_deb; fi
if want tarball; then stage_tarball; fi
stage_wayland

if [ -n "${xpid:-}" ]; then
    stop_app "$xpid"
fi
exit 0
