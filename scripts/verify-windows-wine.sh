#!/usr/bin/env bash
# Runs the Windows DrawerDeck exe and installer under Wine in a throwaway container.
#
#   scripts/verify-windows-wine.sh [--exe PATH] [--image IMAGE]
#
# Default exe: dist/windows/DrawerDeck.exe. The installer is expected next to it as
# DrawerDeck-Setup.exe. The image defaults to archlinux:latest (current Wine from the
# Arch repositories). --image debian:12 selects the Debian 12 fallback (Wine 8.0, which
# cannot run the exe because it lacks bcryptprimitives.dll).
#
# Phase 1, exe smoke: the exe runs with --dev --data-dir <tmp> --bind 127.0.0.1:<port>.
# It must listen within 60 s, stay alive to 10 s, and a screenshot must be written to
# .superpowers/matrix/windows-wine-<image>.png.
# Phase 2, installer: DrawerDeck-Setup.exe /S installs, then the installed files, Start Menu
# shortcut and uninstall key are checked, then the uninstaller /S removes them and the
# user data directory is checked to be kept.
#
# Everything runs under Xvfb inside the container, never on the host display. The Wine
# prefix is throwaway and lives inside the container.
#
# NOTE: Wine is not Windows. A pass here does not verify Windows behaviour.
#
# Exit status: 0 both rows pass, 1 any row fails, 2 setup error.
set -euo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_WINDOWS="$ROOT_DIR/dist/windows"
VERIFY_DIR="$ROOT_DIR/packaging/verify"
OUT_DIR="$ROOT_DIR/.superpowers/matrix"
LOG_DIR="$OUT_DIR/logs"
IMAGE=archlinux:latest
PORT=47781
CONTAINER_TIMEOUT=1800

die() {
    echo "verify-windows-wine: $1" >&2
    exit 2
}

EXE_PATH=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --exe)
            [[ $# -ge 2 ]] || die "--exe needs a path"
            EXE_PATH="$2"
            shift 2
            ;;
        --exe=*)
            EXE_PATH="${1#--exe=}"
            shift
            ;;
        --image)
            [[ $# -ge 2 ]] || die "--image needs an image name"
            IMAGE="$2"
            shift 2
            ;;
        --image=*)
            IMAGE="${1#--image=}"
            shift
            ;;
        -h|--help)
            sed -n '2,22p' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *)
            die "unknown argument: $1"
            ;;
    esac
done

case "$IMAGE" in
    archlinux*) FAMILY=pacman ;;
    debian*|ubuntu*) FAMILY=apt ;;
    *) die "unsupported image $IMAGE (use archlinux:latest or debian:12)" ;;
esac

if [[ -z "$EXE_PATH" ]]; then
    EXE_PATH="$DIST_WINDOWS/DrawerDeck.exe"
fi
[[ -f "$EXE_PATH" ]] || die "exe not found: $EXE_PATH (run scripts/build-desktop.sh first, or pass --exe PATH)"
EXE_DIR="$(cd -- "$(dirname -- "$EXE_PATH")" && pwd)"
EXE_NAME="$(basename -- "$EXE_PATH")"
SETUP_NAME="DrawerDeck-Setup.exe"
[[ -f "$EXE_DIR/$SETUP_NAME" ]] || echo "verify-windows-wine: note: $SETUP_NAME is not next to the exe; the installer row will fail" >&2

command -v docker >/dev/null 2>&1 || die "docker is not installed"
docker info >/dev/null 2>&1 || die "the Docker daemon is not reachable"

mkdir -p "$LOG_DIR"
CNAME="deck-matrix-wine-$$"
cleanup() {
    docker rm -f "$CNAME" >/dev/null 2>&1 || true
}
trap cleanup EXIT
trap 'exit 130' INT TERM

echo "Wine run: $EXE_NAME and $SETUP_NAME in $IMAGE (family $FAMILY)"
echo "NOTE: Wine is not Windows; this does not verify Windows behaviour."

PULL_LOG="$LOG_DIR/windows-wine-pull.log"
if ! docker pull "$IMAGE" >"$PULL_LOG" 2>&1; then
    echo "FAIL    $IMAGE  windows-wine  image pull failed (see $PULL_LOG)"
    exit 1
fi
DIGEST="$(docker image inspect --format '{{index .RepoDigests 0}}' "$IMAGE" 2>/dev/null || echo unknown)"

SLUG="$(printf '%s' "$IMAGE" | tr '/:' '--')"
LOG="$LOG_DIR/windows-wine-$SLUG.log"
if [[ "$FAMILY" == pacman ]]; then
    PKG_CACHE_PATH=/var/cache/pacman/pkg
else
    PKG_CACHE_PATH=/var/cache/apt/archives
fi
set +e
timeout "$CONTAINER_TIMEOUT" docker run --rm --name "$CNAME" \
    -v "$EXE_DIR:/dist:ro" \
    -v "$VERIFY_DIR:/verify:ro" \
    -v "$OUT_DIR:/out" \
    -v "deck-matrix-$SLUG-wine-cache:$PKG_CACHE_PATH" \
    -e DECK_WINE_EXE="/dist/$EXE_NAME" \
    -e DECK_WINE_SETUP="$SETUP_NAME" \
    -e DECK_WINE_PORT="$PORT" \
    -e DECK_WINE_SLUG="$SLUG" \
    -e DECK_MATRIX_FAMILY="$FAMILY" \
    "$IMAGE" /bin/sh /verify/run-wine-in-container.sh >"$LOG" 2>&1
RC=$?
set -e

ROWS=()
for artifact in windows-wine windows-wine-installer; do
    LINE="$(grep "^RESULT|$artifact|" "$LOG" | tail -n 1 || true)"
    if [[ -z "$LINE" ]]; then
        STATUS=FAIL
        REASON="container exited with status $RC without a result for $artifact (see $LOG)"
    else
        STATUS="$(printf '%s' "$LINE" | cut -d'|' -f3)"
        REASON="$(printf '%s' "$LINE" | cut -d'|' -f4-)"
    fi
    ROWS+=("$(printf '%-7s %-18s %-22s %s' "$STATUS" "$IMAGE" "$artifact" "$REASON")")
done

{
    echo "Wine run, $(date +%Y-%m-%d)"
    echo "Exe: $EXE_NAME, installer: $SETUP_NAME (image $IMAGE, digest $DIGEST)"
    echo "NOTE: Wine is not Windows; this does not verify Windows behaviour."
    for row in "${ROWS[@]}"; do
        echo "$row"
    done
} >"$OUT_DIR/windows-wine-$SLUG-summary.txt"
for row in "${ROWS[@]}"; do
    echo "$row"
done
echo "Summary written to $OUT_DIR/windows-wine-$SLUG-summary.txt"

for row in "${ROWS[@]}"; do
    [[ "$row" == PASS* ]] || exit 1
done
exit 0
