#!/bin/sh
# Runs inside one Debian or Ubuntu container as root: an install of the 0.1.x release
# (the deb, then the tarball) and then the new build over it. Reads the files and
# links, the menu entry and the autostart path after each step.
# Mounts: /old (the v0.1.2 release files, read-only), /dist (dist/linux, read-only),
# /verify (read-only), /out (writable, unused for now).
# Environment: DECK_MATRIX_FAMILY (apt), DECK_UP_SLUG (a label for the result lines).
# Prints RESULT|upgrade-deb|... and RESULT|upgrade-tarball|... lines and LOG|... lines.
set -u

VERIFY_DIR=/verify
WORK=/work
SLUG=${DECK_UP_SLUG:-unknown}
DECK_MATRIX_FAMILY=${DECK_MATRIX_FAMILY:-apt}
export DEBIAN_FRONTEND=noninteractive TZ=Etc/UTC

. "$VERIFY_DIR/lib.sh"
. "$VERIFY_DIR/packages.sh"

mkdir -p "$WORK"
fails=""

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

# show DESCRIPTION COMMAND...: logs what the command prints, for the record.
show() {
    desc=$1
    shift
    log "$desc:"
    "$@" 2>&1 | while IFS= read -r line; do log "    $line"; done
}

# deb_status PACKAGE: prints the dpkg status of an installed package, or nothing.
deb_status() {
    dpkg-query -W -f='${Status}' "$1" 2>/dev/null
}

if ! pkg_update >"$WORK/pkg-update.log" 2>&1; then
    log_tail "$WORK/pkg-update.log" 15
    result upgrade-deb FAIL "package index update failed"
    result upgrade-tarball FAIL "package index update failed"
    exit 0
fi

OLD_DEB=$(ls /old/deck-host_*_amd64.deb 2>/dev/null | head -n 1)
NEW_DEB=$(ls /dist/drawerdeck_*_amd64.deb 2>/dev/null | head -n 1)
OLD_TAR=$(ls /old/deck-host-*-linux-x86_64.tar.gz 2>/dev/null | head -n 1)
NEW_TAR=$(ls /dist/drawerdeck-*-linux-x86_64.tar.gz 2>/dev/null | head -n 1)

# ---- deb: 0.1.x package, then the new package over it ------------------------
deb_reason=""
if [ -z "$OLD_DEB" ] || [ -z "$NEW_DEB" ]; then
    deb_reason="missing the old or the new .deb (old: ${OLD_DEB:-none}, new: ${NEW_DEB:-none})"
else
    log "old deb: $(basename "$OLD_DEB"); new deb: $(basename "$NEW_DEB")"
    if ! apt-get install -y --no-install-recommends "$OLD_DEB" >"$WORK/deb-old.log" 2>&1; then
        log_tail "$WORK/deb-old.log" 20
        deb_reason="installing the 0.1.x deb failed"
    fi
fi
if [ -z "$deb_reason" ]; then
    check "0.1.x deb installs the deck-host program" test -x /usr/bin/deck-host
    check "0.1.x deb is installed as deck-host" sh -c "dpkg-query -W -f='\${Status}' deck-host | grep -q 'install ok installed'"
    show "0.1.x menu entry Exec" grep '^Exec=' /usr/share/applications/deck-host.desktop

    if ! apt-get install -y --no-install-recommends "$NEW_DEB" >"$WORK/deb-new.log" 2>&1; then
        log_tail "$WORK/deb-new.log" 30
        deb_reason="installing the new deb over the 0.1.x one failed"
    fi
fi
if [ -z "$deb_reason" ]; then
    check "new deb is installed as drawerdeck" sh -c "dpkg-query -W -f='\${Status}' drawerdeck | grep -q 'install ok installed'"
    check "the deck-host package is gone (replaced)" sh -c "! dpkg-query -W -f='\${Status}' deck-host 2>/dev/null | grep -q 'install ok installed'"
    check "/usr/bin/drawerdeck is installed" test -x /usr/bin/drawerdeck
    check "/usr/bin/deck-host is a link to drawerdeck" sh -c '[ "$(readlink /usr/bin/deck-host)" = drawerdeck ]'
    check "menu entry runs drawerdeck" grep -qx 'Exec=drawerdeck' /usr/share/applications/deck-host.desktop
    check "menu entry is named DrawerDeck" grep -qx 'Name=DrawerDeck' /usr/share/applications/deck-host.desktop
    check "menu entry keeps the deck-host icon" grep -qx 'Icon=deck-host' /usr/share/applications/deck-host.desktop
    check "udev rule still installed" test -f /usr/lib/udev/rules.d/70-deck-uinput.rules
    check "drawerdeck --help names DrawerDeck" sh -c 'drawerdeck --help 2>&1 | grep -q "Usage: drawerdeck"'
    check "deck-host (the old path, kept as a link) runs" sh -c '/usr/bin/deck-host --help >/dev/null 2>&1'
    show "dpkg -L drawerdeck (bin and share only)" sh -c "dpkg -L drawerdeck | grep -E '^/(usr/bin|usr/share/applications)'"
    dpkg-query -W -f='${Status}\n' drawerdeck deck-host 2>&1 | while IFS= read -r line; do log "dpkg status: $line"; done
fi
if [ -n "$deb_reason" ]; then
    result upgrade-deb FAIL "$SLUG: $deb_reason${fails:+; $fails}"
elif [ -n "$fails" ]; then
    result upgrade-deb FAIL "$SLUG:$fails"
else
    result upgrade-deb PASS "$SLUG: 0.1.x deb replaced by drawerdeck; link, menu entry, udev rule and --help checked"
fi
fails=""

# ---- tarball: 0.1.x install.sh, then the new install.sh over it --------------
tar_reason=""
TAR_OLD_DIR="$WORK/tar-old"
TAR_NEW_DIR="$WORK/tar-new"
PREFIX="$WORK/prefix"
PREFIX2="$WORK/prefix2"
rm -rf "$TAR_OLD_DIR" "$TAR_NEW_DIR" "$PREFIX" "$PREFIX2"
mkdir -p "$TAR_OLD_DIR" "$TAR_NEW_DIR"
if [ -z "$OLD_TAR" ] || [ -z "$NEW_TAR" ]; then
    tar_reason="missing the old or the new tarball"
elif ! tar -xzf "$OLD_TAR" -C "$TAR_OLD_DIR" || ! tar -xzf "$NEW_TAR" -C "$TAR_NEW_DIR"; then
    tar_reason="could not unpack a tarball"
fi
OLD_INSTALL=$(ls "$TAR_OLD_DIR"/*/install.sh 2>/dev/null | head -n 1)
NEW_INSTALL=$(ls "$TAR_NEW_DIR"/*/install.sh 2>/dev/null | head -n 1)
if [ -z "$tar_reason" ] && { [ -z "$OLD_INSTALL" ] || [ -z "$NEW_INSTALL" ]; }; then
    tar_reason="install.sh is missing from a tarball"
fi
if [ -z "$tar_reason" ]; then
    sh "$OLD_INSTALL" --prefix "$PREFIX" >"$WORK/tar-old-install.log" 2>&1 || tar_reason="0.1.x install.sh failed"
fi
if [ -z "$tar_reason" ]; then
    check "0.1.x tarball installs bin/deck-host" test -x "$PREFIX/bin/deck-host"
    show "0.1.x menu entry Exec" grep '^Exec=' "$PREFIX/share/applications/deck-host.desktop"
    sh "$NEW_INSTALL" --prefix "$PREFIX" >"$WORK/tar-new-install.log" 2>&1 || tar_reason="new install.sh failed over the 0.1.x install"
fi
if [ -z "$tar_reason" ]; then
    check "new install puts bin/drawerdeck in place" test -x "$PREFIX/bin/drawerdeck"
    check "bin/deck-host is a link to drawerdeck" sh -c "[ \"\$(readlink '$PREFIX/bin/deck-host')\" = drawerdeck ]"
    check "menu entry Exec is the drawerdeck path" grep -qx "Exec=\"$PREFIX/bin/drawerdeck\"" "$PREFIX/share/applications/deck-host.desktop"
    check "menu entry keeps one file, deck-host.desktop" sh -c "[ \"\$(ls '$PREFIX/share/applications' | grep -c deck)\" = 1 ]"
    check "icons are in place" test -f "$PREFIX/share/icons/hicolor/256x256/apps/deck-host.png"
    check "the old path (autostart) runs the new program" sh -c "'$PREFIX/bin/deck-host' --help >/dev/null 2>&1"
    check "the new path runs" sh -c "'$PREFIX/bin/drawerdeck' --help 2>&1 | grep -q 'Usage: drawerdeck'"
    # Uninstall the new one: the program, the link and the menu entry all go.
    sh "$TAR_NEW_DIR"/*/uninstall.sh --prefix "$PREFIX" >"$WORK/tar-uninstall.log" 2>&1 || tar_reason="new uninstall.sh failed"
fi
if [ -z "$tar_reason" ]; then
    check "uninstall removes bin/drawerdeck" sh -c "! test -e '$PREFIX/bin/drawerdeck'"
    check "uninstall removes the deck-host link" sh -c "! test -e '$PREFIX/bin/deck-host'"
    check "uninstall removes the menu entry" sh -c "! test -e '$PREFIX/share/applications/deck-host.desktop'"
    # 0.1.x install, removed by the new uninstall.sh: the old files go too.
    sh "$OLD_INSTALL" --prefix "$PREFIX2" >/dev/null 2>&1 || tar_reason="second 0.1.x install failed"
    sh "$TAR_NEW_DIR"/*/uninstall.sh --prefix "$PREFIX2" >/dev/null 2>&1 || tar_reason="new uninstall of a 0.1.x install failed"
    check "new uninstall removes a 0.1.x install (bin/deck-host)" sh -c "! test -e '$PREFIX2/bin/deck-host'"
    check "new uninstall removes a 0.1.x menu entry" sh -c "! test -e '$PREFIX2/share/applications/deck-host.desktop'"
fi
if [ -n "$tar_reason" ]; then
    result upgrade-tarball FAIL "$SLUG: $tar_reason${fails:+; $fails}"
elif [ -n "$fails" ]; then
    result upgrade-tarball FAIL "$SLUG:$fails"
else
    result upgrade-tarball PASS "$SLUG: 0.1.x install.sh then new install.sh, link, menu entry, --help, uninstall of both checked"
fi
exit 0
