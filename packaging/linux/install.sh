#!/bin/sh
# Install Deck Host for the current user. Needs no root access and never uses sudo.
#
#   ./install.sh [--prefix DIR]
#
# The default prefix is ~/.local. Files go to:
#   DIR/bin/deck-host                                   the program
#   DIR/share/applications/deck-host.desktop            menu entry (absolute Exec path)
#   DIR/share/icons/hicolor/<size>/apps/deck-host.png   icons
#   DIR/share/icons/hicolor/scalable/apps/deck-host.svg
set -eu

usage() {
    cat <<USAGE
Usage: ./install.sh [--prefix DIR]

Installs Deck Host for the current user. Default prefix: \$HOME/.local
USAGE
}

die() {
    printf 'install.sh: %s\n' "$1" >&2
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

SOURCE_DIR="$(cd -- "$(dirname -- "$0")" && pwd)"
PAYLOAD="$SOURCE_DIR/usr"
[ -f "$PAYLOAD/bin/deck-host" ] || die "usr/bin/deck-host is missing; run install.sh from the unpacked archive"
[ -f "$PAYLOAD/share/applications/deck-host.desktop" ] || die "desktop template is missing from the archive"

BIN_DIR="$PREFIX/bin"
APPS_DIR="$PREFIX/share/applications"
ICON_ROOT="$PREFIX/share/icons/hicolor"

# Quote a path for a desktop entry Exec key: double quotes, with \ " ` and $
# escaped and % doubled.
exec_quote() {
    printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/`/\\`/g' -e 's/\$/\\$/g' -e 's/%/%%/g'
}

install -d "$BIN_DIR" "$APPS_DIR"
install -m 0755 "$PAYLOAD/bin/deck-host" "$BIN_DIR/deck-host"

EXEC_VALUE="\"$(exec_quote "$BIN_DIR/deck-host")\""
DESKTOP_TMP="$APPS_DIR/.deck-host.desktop.tmp.$$"
DECK_EXEC_LINE="Exec=$EXEC_VALUE" awk '/^Exec=/ { print ENVIRON["DECK_EXEC_LINE"]; next } { print }' \
    "$PAYLOAD/share/applications/deck-host.desktop" > "$DESKTOP_TMP"
chmod 0644 "$DESKTOP_TMP"
mv -f "$DESKTOP_TMP" "$APPS_DIR/deck-host.desktop"

for size in 16 32 48 64 128 256 512; do
    install -d "$ICON_ROOT/${size}x${size}/apps"
    install -m 0644 "$PAYLOAD/share/icons/hicolor/${size}x${size}/apps/deck-host.png" \
        "$ICON_ROOT/${size}x${size}/apps/deck-host.png"
done
install -d "$ICON_ROOT/scalable/apps"
install -m 0644 "$PAYLOAD/share/icons/hicolor/scalable/apps/deck-host.svg" \
    "$ICON_ROOT/scalable/apps/deck-host.svg"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "$ICON_ROOT" >/dev/null 2>&1 || true
fi

echo "Installed Deck Host to $BIN_DIR/deck-host"
echo "Menu entry: $APPS_DIR/deck-host.desktop"
case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *) echo "Note: $BIN_DIR is not on your PATH. Start Deck Host from the application menu." ;;
esac
echo "One more step for mouse and keyboard control: open Deck Host and use the button"
echo "that sets up input access. Pairing and the phone app work without it."
