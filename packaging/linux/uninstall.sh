#!/bin/sh
# Remove what install.sh installed for the current user, including an install from 0.1.x. Needs no root access.
#
#   ./uninstall.sh [--prefix DIR]
#
# Settings, pairings and the phone identity are kept. Delete the data folder
# printed at the end to remove them as well.
set -eu

usage() {
    cat <<USAGE
Usage: ./uninstall.sh [--prefix DIR]

Removes DrawerDeck installed by install.sh. Default prefix: \$HOME/.local
USAGE
}

die() {
    printf 'uninstall.sh: %s\n' "$1" >&2
    exit 1
}

PREFIX="${HOME:?HOME is not set}/.local"
while [ "$#" -gt 0 ]; do
    case "$1" in
        --prefix)
            [ "$#" -ge 2 ] || die "--prefix needs a directory"
            PREFIX="$2"
            shift 2
            ;;
        --prefix=*)
            PREFIX="${1#--prefix=}"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "unknown argument: $1"
            ;;
    esac
done

case "$PREFIX" in
    /*) ;;
    *) PREFIX="$(pwd)/$PREFIX" ;;
esac
PREFIX="${PREFIX%/}"

BIN_DIR="$PREFIX/bin"
APPS_DIR="$PREFIX/share/applications"
ICON_ROOT="$PREFIX/share/icons/hicolor"

rm -f "$BIN_DIR/drawerdeck" "$BIN_DIR/deck-host" "$APPS_DIR/deck-host.desktop"
for size in 16 32 48 64 128 256 512; do
    rm -f "$ICON_ROOT/${size}x${size}/apps/deck-host.png"
done

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "$ICON_ROOT" >/dev/null 2>&1 || true
fi

echo "Removed DrawerDeck from $PREFIX."
echo "Settings and pairings were kept in ${XDG_DATA_HOME:-$HOME/.local/share}/deck."
