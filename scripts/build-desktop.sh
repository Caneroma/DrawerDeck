#!/usr/bin/env bash
# Build one-click Open Deck desktop artifacts for Linux (and Windows via mingw).
#
# Linux defaults to the portable pipeline (./scripts/build-linux-portable.sh):
# the binary is compiled inside Debian 11 (glibc 2.31) with Docker, verified to
# require no GLIBC symbol newer than 2.31, wrapped in an AppImage, and packaged
# as a .deb and a no-root tarball installer. If Docker is unavailable the script
# falls back to a host cargo build with a warning; --host-linux-build forces that
# host build (which links this machine's newer glibc and is not portable to older
# distros, and does not produce the AppImage, .deb or tarball).
#
# Outputs (untracked, see .gitignore):
#   dist/linux/deck-host                                 Linux GUI binary (portable)
#   dist/linux/DeckHost-x86_64.AppImage                  one-file AppImage (portable pipeline)
#   dist/linux/DeckHost-x86_64.AppImage.sha256           checksum for the AppImage
#   dist/linux/deck-host_<version>_amd64.deb             Debian/Ubuntu/Mint package
#   dist/linux/deck-host-<version>-linux-x86_64.tar.gz   tarball with install.sh and uninstall.sh
#   dist/windows/DeckHost.exe                            Windows GUI-subsystem binary (GNU cross-build, stripped,
#                                                        icon, version info and manifest embedded)
#   dist/windows/DeckHost.exe.sha256                     checksum for the exe
#   dist/windows/DeckHost-Setup.exe                      per-user NSIS installer (Debian 12 container, nsis package)
#   dist/windows/DeckHost-Setup.exe.sha256               checksum for the installer
#
# The installer step has a timeout (DECK_INSTALLER_TIMEOUT, default 600 seconds). Its apt
# step is retried up to 3 times inside the container.
#
# Usage: ./scripts/build-desktop.sh [--linux-only | --windows-only] [--no-appimage]
#                                   [--host-linux-build] [--rebuild-image] [--no-smoke]
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT_DIR"

export PATH="$HOME/.cargo/bin:$PATH"

LINUX_ONLY=0
WINDOWS_ONLY=0
NO_APPIMAGE=0
HOST_LINUX_BUILD=0
REBUILD_IMAGE=0
NO_SMOKE=0
for arg in "$@"; do
    case "$arg" in
        --linux-only) LINUX_ONLY=1 ;;
        --windows-only) WINDOWS_ONLY=1 ;;
        --no-appimage) NO_APPIMAGE=1 ;;
        --host-linux-build) HOST_LINUX_BUILD=1 ;;
        --rebuild-image) REBUILD_IMAGE=1 ;;
        --no-smoke) NO_SMOKE=1 ;;
        -h|--help)
            echo "Usage: ./scripts/build-desktop.sh [--linux-only | --windows-only] [--no-appimage] [--host-linux-build] [--rebuild-image] [--no-smoke]"
            echo "  --linux-only        Skip the Windows GNU cross-build"
            echo "  --windows-only      Skip the Linux build (exe and installer only)"
            echo "  --no-appimage       Skip the AppImage in the portable Linux pipeline"
            echo "  --host-linux-build  Build Linux on the host instead of Docker (not portable)"
            echo "  --rebuild-image     Rebuild the portable Docker image without cache"
            echo "  --no-smoke          Skip the GUI launch smoke test of Linux artifacts"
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
APPIMAGE_NAME="DeckHost-x86_64.AppImage"
APPIMAGE_PATH="$DIST_LINUX/$APPIMAGE_NAME"
WINDOWS_TARGET="x86_64-pc-windows-gnu"
WINDOWS_EXE="DeckHost.exe"

echo "==> Deck desktop build: $ROOT_DIR"
mkdir -p "$DIST_LINUX"

build_linux_on_host() {
    echo "==> cargo build --release -p deck-desktop (host toolchain)"
    cargo build --release -p deck-desktop
    install -m 0755 "$ROOT_DIR/target/release/deck-desktop" "$DIST_LINUX/deck-host"
    if command -v objdump >/dev/null 2>&1; then
        local max_glibc
        max_glibc="$(objdump -T "$DIST_LINUX/deck-host" 2>/dev/null \
            | grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' | sed 's/^GLIBC_//' | sort -uV | tail -n 1 || true)"
        if [[ -n "$max_glibc" ]]; then
            echo "==> host Linux binary GLIBC ceiling: GLIBC_$max_glibc (host-only, not portable to older distros)"
        fi
    fi
}

if [[ "$LINUX_ONLY" -eq 1 && "$WINDOWS_ONLY" -eq 1 ]]; then
    echo "ERROR: --linux-only and --windows-only cannot be combined" >&2
    exit 2
fi

APPIMAGE_BUILT=0
if [[ "$WINDOWS_ONLY" -eq 1 ]]; then
    echo "==> Linux build skipped (--windows-only)"
elif [[ "$HOST_LINUX_BUILD" -eq 1 ]]; then
    echo "==> WARNING: --host-linux-build selected; the Linux binary links this host's glibc and is NOT portable."
    build_linux_on_host
    echo "==> AppImage skipped (host build; run without --host-linux-build for the portable AppImage)"
elif command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
    portable_args=()
    [[ "$NO_APPIMAGE" -eq 1 ]] && portable_args+=(--no-appimage)
    [[ "$REBUILD_IMAGE" -eq 1 ]] && portable_args+=(--rebuild-image)
    [[ "$NO_SMOKE" -eq 1 ]] && portable_args+=(--no-smoke)
    echo "==> Linux build: portable Docker pipeline (Debian 11 / glibc 2.31)"
    "$SCRIPT_DIR/build-linux-portable.sh" "${portable_args[@]}"
    [[ "$NO_APPIMAGE" -eq 0 ]] && APPIMAGE_BUILT=1
else
    echo "==> WARNING: Docker is unavailable; falling back to a host Linux build."
    echo "            The resulting binary links this host's glibc and is NOT portable to older distros,"
    echo "            and no AppImage is produced. Install/start Docker and rerun for the portable build."
    build_linux_on_host
fi

WINDOWS_STATUS="built"
INSTALLER_STATUS="not built"
DECK_VERSION="$(sed -n 's/^version = "\([^"]*\)"$/\1/p' "$ROOT_DIR/crates/desktop/Cargo.toml" | head -n 1)"
if [[ -z "$DECK_VERSION" ]]; then
    echo "ERROR: could not read the version from crates/desktop/Cargo.toml" >&2
    exit 1
fi

build_windows_installer() {
    rm -f "$DIST_WINDOWS/DeckHost-Setup.exe" "$DIST_WINDOWS/DeckHost-Setup.exe.sha256"
    if ! command -v docker >/dev/null 2>&1 || ! docker info >/dev/null 2>&1; then
        INSTALLER_STATUS="skipped (Docker is unavailable; DeckHost-Setup.exe not built)"
        echo "==> WARNING: Docker is unavailable; skipping the Windows installer (DeckHost-Setup.exe)."
        echo "            Start Docker and rerun to build it. The exe is still produced."
        return 0
    fi
    echo "==> NSIS installer: Debian 12 container with the nsis package"
    local part="$DIST_WINDOWS/.DeckHost-Setup.exe.part"
    local timeout_s="${DECK_INSTALLER_TIMEOUT:-600}"
    local name="deck-nsis-$$"
    local rc=0
    rm -f "$part"
    # The whole container run is bounded. apt is retried up to 3 attempts inside the container.
    timeout --kill-after=30 "$timeout_s" docker run --rm --name "$name" \
        -e HOST_UID="$(id -u)" \
        -e HOST_GID="$(id -g)" \
        -e DECK_VERSION="$DECK_VERSION" \
        -v "$DIST_WINDOWS:/out" \
        -v "$ROOT_DIR/packaging:/pkg:ro" \
        -v "$ROOT_DIR/LICENSE-MIT:/licences/LICENSE-MIT:ro" \
        -v "$ROOT_DIR/LICENSE-APACHE:/licences/LICENSE-APACHE:ro" \
        -v "$ROOT_DIR/THIRD_PARTY_LICENSES.md:/licences/THIRD_PARTY_LICENSES.md:ro" \
        debian:12 \
        sh -c 'set -eu
            export DEBIAN_FRONTEND=noninteractive
            apt_try() {
                attempt=1
                while ! "$@"; do
                    if [ "$attempt" -ge 3 ]; then
                        echo "ERROR: apt failed after 3 attempts (package download problem)" >&2
                        return 1
                    fi
                    attempt=$((attempt + 1))
                    echo "apt attempt $((attempt - 1)) failed; retrying (attempt $attempt of 3) in 15 s" >&2
                    sleep 15
                done
            }
            apt_try sh -c "apt-get -o Acquire::Retries=3 -o Acquire::http::Timeout=60 update >/dev/null"
            apt_try sh -c "apt-get -o Acquire::Retries=3 -o Acquire::http::Timeout=60 install -y --no-install-recommends nsis >/dev/null"
            makensis -V2 -DVERSION="$DECK_VERSION" -DSTAGE_EXE=/out/DeckHost.exe \
                -DOUT_FILE=/out/.DeckHost-Setup.exe.part -DICON_FILE=/pkg/brand/open-deck.ico \
                /pkg/windows/installer.nsi
            chown "$HOST_UID:$HOST_GID" /out/.DeckHost-Setup.exe.part' || rc=$?
    if [[ "$rc" -eq 124 || "$rc" -eq 137 ]]; then
        docker rm -f "$name" >/dev/null 2>&1 || true
        echo "ERROR: the Windows installer build timed out after ${timeout_s} s." >&2
        echo "       A package download inside the Debian 12 container most likely hung." >&2
        echo "       Check the network and rerun, or raise DECK_INSTALLER_TIMEOUT (seconds)." >&2
        return 1
    fi
    if [[ "$rc" -ne 0 ]]; then
        docker rm -f "$name" >/dev/null 2>&1 || true
        echo "ERROR: the Windows installer build failed (container exit $rc)." >&2
        return 1
    fi
    if [[ ! -s "$part" ]]; then
        echo "ERROR: the NSIS build did not produce $part" >&2
        return 1
    fi
    mv -f "$part" "$DIST_WINDOWS/DeckHost-Setup.exe"
    INSTALLER_STATUS="built"
}

if [[ "$LINUX_ONLY" -eq 1 ]]; then
    WINDOWS_STATUS="skipped (--linux-only)"
    echo "==> Windows GNU release build skipped (--linux-only)"
elif command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-x86_64-w64-mingw32-gcc}"
    echo "==> cargo build --release -p deck-desktop --target $WINDOWS_TARGET"
    cargo build --release -p deck-desktop --target "$WINDOWS_TARGET"

    WINDOWS_EXE_SRC="$ROOT_DIR/target/$WINDOWS_TARGET/release/deck-desktop.exe"
    mkdir -p "$DIST_WINDOWS"
    # Names from earlier builds of this script; replaced by the single DeckHost.exe name.
    rm -f "$DIST_WINDOWS/Deck Host.exe" "$DIST_WINDOWS/deck-host.exe"
    install -m 0755 "$WINDOWS_EXE_SRC" "$DIST_WINDOWS/$WINDOWS_EXE"

    if command -v x86_64-w64-mingw32-objdump >/dev/null 2>&1; then
        PE_SUBSYSTEM="$(x86_64-w64-mingw32-objdump -p "$DIST_WINDOWS/$WINDOWS_EXE" | grep -E '^[[:space:]]*Subsystem[[:space:]]' | head -n 1 | xargs)"
        echo "==> Windows PE: $PE_SUBSYSTEM"
        if [[ "$PE_SUBSYSTEM" != *"Windows GUI"* ]]; then
            echo "ERROR: Windows executable is not a GUI-subsystem PE (it would open a console)" >&2
            exit 1
        fi
        if ! x86_64-w64-mingw32-objdump -h "$DIST_WINDOWS/$WINDOWS_EXE" | grep -q '\.rsrc'; then
            echo "ERROR: Windows executable has no .rsrc section (icon, version info and manifest missing)" >&2
            exit 1
        fi
    else
        echo "==> x86_64-w64-mingw32-objdump not installed; skipped PE subsystem and resource check"
    fi

    (cd "$DIST_WINDOWS" && sha256sum "$WINDOWS_EXE" > "$WINDOWS_EXE.sha256")
    (cd "$DIST_WINDOWS" && sha256sum -c "$WINDOWS_EXE.sha256")
    build_windows_installer
    if [[ "$INSTALLER_STATUS" == built ]]; then
        (cd "$DIST_WINDOWS" && sha256sum DeckHost-Setup.exe > DeckHost-Setup.exe.sha256 && sha256sum -c DeckHost-Setup.exe.sha256)
    fi
else
    WINDOWS_STATUS="skipped (x86_64-w64-mingw32-gcc not installed; no toolchains changed)"
    echo "ERROR: Windows GNU release build skipped: x86_64-w64-mingw32-gcc is not installed." >&2
    echo "       Linux artifacts were built; rerun with --linux-only to skip Windows deliberately." >&2
fi

echo
echo "==> Deck desktop build summary"
if [[ -f "$DIST_LINUX/deck-host" ]]; then
    artifact="$DIST_LINUX/deck-host"
    printf '%-52s %10s bytes  sha256 %s\n' "${artifact#"$ROOT_DIR/"}" "$(stat -c '%s' "$artifact")" "$(sha256sum "$artifact" | awk '{print $1}')"
fi
if [[ "$APPIMAGE_BUILT" -eq 1 ]]; then
    for artifact in "$APPIMAGE_PATH" "$APPIMAGE_PATH.sha256" \
        "$DIST_LINUX"/deck-host_*_amd64.deb "$DIST_LINUX"/deck-host-*-linux-x86_64.tar.gz; do
        if [[ -f "$artifact" ]]; then
            printf '%-52s %10s bytes  sha256 %s\n' "${artifact#"$ROOT_DIR/"}" "$(stat -c '%s' "$artifact")" "$(sha256sum "$artifact" | awk '{print $1}')"
        fi
    done
fi
if [[ -f "$DIST_WINDOWS/$WINDOWS_EXE" ]]; then
    for artifact in "$DIST_WINDOWS/$WINDOWS_EXE" "$DIST_WINDOWS/DeckHost-Setup.exe"; do
        if [[ -f "$artifact" ]]; then
            printf '%-52s %10s bytes  sha256 %s\n' "${artifact#"$ROOT_DIR/"}" "$(stat -c '%s' "$artifact")" "$(sha256sum "$artifact" | awk '{print $1}')"
        fi
    done
fi
echo "Windows build: $WINDOWS_STATUS"
echo "Windows installer: $INSTALLER_STATUS"
if [[ "$WINDOWS_STATUS" == skipped* && "$LINUX_ONLY" -eq 0 ]]; then
    exit 1
fi
