#!/bin/sh
# Builds drawerdeck_<version>_amd64.deb from a staged payload. Runs inside the
# Debian 11 build image (scripts/build-linux-portable.sh starts it with docker run),
# which provides dpkg-deb.
#
# Environment:
#   DECK_VERSION   package version, for example 0.2.0
#   DECK_PAYLOAD   directory holding usr/ (binary, desktop entry, icons, udev files)
#   DECK_DEB_OUT   output .deb path
#   HOST_UID/GID   owner handed back for the output file
set -eu

: "${DECK_VERSION:?DECK_VERSION is required}"
: "${DECK_PAYLOAD:?DECK_PAYLOAD is required}"
: "${DECK_DEB_OUT:?DECK_DEB_OUT is required}"
HOST_UID="${HOST_UID:-0}"
HOST_GID="${HOST_GID:-0}"

WORK="$(mktemp -d)"
TMP_DEB="$DECK_DEB_OUT.tmp.$$"
trap 'rm -rf "$WORK"; rm -f "$TMP_DEB"' EXIT

STAGE="$WORK/root"
mkdir -p "$STAGE"
cp -R "$DECK_PAYLOAD/usr" "$STAGE/usr"
find "$STAGE/usr" -type d -exec chmod 0755 {} +
find "$STAGE/usr" -type f -exec chmod 0644 {} +
chmod 0755 "$STAGE/usr/bin/drawerdeck"
# Earlier versions installed the program as deck-host, and their autostart entries name that path.
ln -s drawerdeck "$STAGE/usr/bin/deck-host"

INSTALLED_KIB="$(du -sk "$STAGE/usr" | cut -f1)"

mkdir -p "$STAGE/DEBIAN"
cat > "$STAGE/DEBIAN/control" <<CONTROL
Package: drawerdeck
Version: $DECK_VERSION
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Deck <noreply@localhost>
Provides: deck-host
Conflicts: deck-host
Replaces: deck-host
Installed-Size: $INSTALLED_KIB
Depends: libc6 (>= 2.31), libxkbcommon0, libxkbcommon-x11-0, libgl1 | libegl1, libwayland-client0 | libx11-6, libx11-xcb1, libxcursor1, libxi6
Description: Control your PC from a phone or tablet browser
 DrawerDeck runs on this PC and serves a browser client over the local network.
 Pair a phone or tablet by scanning the QR code shown in the window, then
 approve the request there.
 .
 Mouse and keyboard control on Linux writes to /dev/uinput. This package
 installs a udev rule that grants access to the user at the local seat and
 loads the uinput kernel module.
CONTROL

cat > "$STAGE/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
case "$1" in
    configure)
        if command -v udevadm >/dev/null 2>&1; then
            udevadm control --reload-rules || true
            udevadm trigger --subsystem-match=misc --sysname-match=uinput || true
        fi
        if command -v modprobe >/dev/null 2>&1; then
            modprobe uinput || true
        fi
        if command -v gtk-update-icon-cache >/dev/null 2>&1; then
            gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
        fi
        if command -v update-desktop-database >/dev/null 2>&1; then
            update-desktop-database -q /usr/share/applications || true
        fi
        ;;
esac
exit 0
POSTINST

cat > "$STAGE/DEBIAN/postrm" <<'POSTRM'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || true
fi
exit 0
POSTRM

chmod 0755 "$STAGE/DEBIAN/postinst" "$STAGE/DEBIAN/postrm"
sh -n "$STAGE/DEBIAN/postinst"
sh -n "$STAGE/DEBIAN/postrm"

if command -v fakeroot >/dev/null 2>&1; then
    fakeroot dpkg-deb --build "$STAGE" "$TMP_DEB"
else
    dpkg-deb --root-owner-group --build "$STAGE" "$TMP_DEB"
fi

echo "==> dpkg-deb --info"
dpkg-deb --info "$TMP_DEB"
echo "==> dpkg-deb --contents"
dpkg-deb --contents "$TMP_DEB"

mv -f "$TMP_DEB" "$DECK_DEB_OUT"
chmod 0644 "$DECK_DEB_OUT"
chown "$HOST_UID:$HOST_GID" "$DECK_DEB_OUT"
echo "==> built $DECK_DEB_OUT ($(stat -c '%s' "$DECK_DEB_OUT") bytes)"
