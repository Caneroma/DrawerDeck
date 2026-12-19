#!/usr/bin/env bash
# Build one-click Deck Host desktop artifacts for Linux (and Windows via mingw).
#
# Outputs (untracked, see .gitignore):
#   dist/linux/deck-host          Linux GUI binary
#   dist/linux/deck-host.svg      launcher icon
#   dist/linux/Deck Host.desktop  launcher (absolute Exec/Icon for this checkout)
#   dist/windows/Deck Host.exe    Windows GUI-subsystem binary (GNU cross-build)
#   dist/windows/deck-host.exe    identical copy without spaces in the name
#
# Usage: ./scripts/build-desktop.sh [--linux-only]
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT_DIR"

export PATH="$HOME/.cargo/bin:$PATH"

LINUX_ONLY=0
for arg in "$@"; do
    case "$arg" in
        --linux-only) LINUX_ONLY=1 ;;
        -h|--help)
            echo "Usage: ./scripts/build-desktop.sh [--linux-only]"
            exit 0
            ;;
        *)
            echo "ERROR: unknown argument: $arg" >&2
            exit 2
            ;;
    esac
done

DIST_LINUX="$ROOT_DIR/dist/linux"
DIST_WINDOWS="$ROOT_DIR/dist/windows"
ICON_SRC="$ROOT_DIR/packaging/linux/deck-host.svg"
ICON_DEST="$DIST_LINUX/deck-host.svg"
DESKTOP_FILE="$DIST_LINUX/Deck Host.desktop"
WINDOWS_TARGET="x86_64-pc-windows-gnu"

echo "==> Deck desktop build: $ROOT_DIR"

echo "==> cargo build --release -p deck-desktop"
cargo build --release -p deck-desktop

mkdir -p "$DIST_LINUX"
install -m 0755 "$ROOT_DIR/target/release/deck-desktop" "$DIST_LINUX/deck-host"
cp "$ICON_SRC" "$ICON_DEST"
chmod 0644 "$ICON_DEST"

case "$DIST_LINUX" in
    *" "*) EXEC_LINE="Exec=\"$DIST_LINUX/deck-host\"" ;;
    *) EXEC_LINE="Exec=$DIST_LINUX/deck-host" ;;
esac

cat > "$DESKTOP_FILE" <<DESKTOP
[Desktop Entry]
Type=Application
Version=1.0
Name=Deck Host
GenericName=Phone Companion Host
Comment=Connect the Deck Android app to this PC over the local network
$EXEC_LINE
Icon=$ICON_DEST
Terminal=false
Categories=Network;
StartupNotify=true
StartupWMClass=deck-host
DESKTOP
chmod 0644 "$DESKTOP_FILE"

if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$DESKTOP_FILE"
    echo "==> desktop-file-validate: passed"
else
    echo "==> desktop-file-validate not installed; skipped launcher validation"
fi

WINDOWS_STATUS="built"
if [[ "$LINUX_ONLY" -eq 1 ]]; then
    WINDOWS_STATUS="skipped (--linux-only)"
    echo "==> Windows GNU release build skipped (--linux-only)"
elif command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-x86_64-w64-mingw32-gcc}"
    echo "==> cargo build --release -p deck-desktop --target $WINDOWS_TARGET"
    cargo build --release -p deck-desktop --target "$WINDOWS_TARGET"

    WINDOWS_EXE_SRC="$ROOT_DIR/target/$WINDOWS_TARGET/release/deck-desktop.exe"
    mkdir -p "$DIST_WINDOWS"
    install -m 0755 "$WINDOWS_EXE_SRC" "$DIST_WINDOWS/Deck Host.exe"
    cp "$DIST_WINDOWS/Deck Host.exe" "$DIST_WINDOWS/deck-host.exe"

    if command -v x86_64-w64-mingw32-objdump >/dev/null 2>&1; then
        PE_SUBSYSTEM="$(x86_64-w64-mingw32-objdump -p "$DIST_WINDOWS/Deck Host.exe" | grep -E '^[[:space:]]*Subsystem[[:space:]]' | head -n 1 | xargs)"
        echo "==> Windows PE: $PE_SUBSYSTEM"
        if [[ "$PE_SUBSYSTEM" != *"Windows GUI"* ]]; then
            echo "ERROR: Windows executable is not a GUI-subsystem PE (it would open a console)" >&2
            exit 1
        fi
    else
        echo "==> x86_64-w64-mingw32-objdump not installed; skipped PE subsystem check"
    fi
else
    WINDOWS_STATUS="skipped (x86_64-w64-mingw32-gcc not installed; no toolchains changed)"
    echo "ERROR: Windows GNU release build skipped: x86_64-w64-mingw32-gcc is not installed." >&2
    echo "       Linux artifacts were built; rerun with --linux-only to skip Windows deliberately." >&2
fi

echo
echo "==> Deck desktop build summary"
for artifact in "$DIST_LINUX/deck-host" "$DESKTOP_FILE" "$ICON_DEST"; do
    if [[ -f "$artifact" ]]; then
        printf '%-44s %10s bytes  sha256 %s\n' "${artifact#"$ROOT_DIR/"}" "$(stat -c '%s' "$artifact")" "$(sha256sum "$artifact" | awk '{print $1}')"
    fi
done
if [[ -f "$DIST_WINDOWS/Deck Host.exe" ]]; then
    for artifact in "$DIST_WINDOWS/Deck Host.exe" "$DIST_WINDOWS/deck-host.exe"; do
        printf '%-44s %10s bytes  sha256 %s\n' "${artifact#"$ROOT_DIR/"}" "$(stat -c '%s' "$artifact")" "$(sha256sum "$artifact" | awk '{print $1}')"
    done
fi
echo "Windows build: $WINDOWS_STATUS"
if [[ "$WINDOWS_STATUS" == skipped* && "$LINUX_ONLY" -eq 0 ]]; then
    exit 1
fi
