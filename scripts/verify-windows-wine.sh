#!/usr/bin/env bash
# Smoke-runs the Windows Deck Host exe under Wine in a Debian 12 container.
#
#   scripts/verify-windows-wine.sh [--exe PATH] [--image IMAGE]
#
# Default exe: dist/windows/DeckHost.exe if it exists, otherwise dist/windows/Deck Host.exe.
# The exe's folder is mounted read-only. The run needs the port to listen within 60 s,
# the process to stay alive at 10 s, and a screenshot to be written to
# .superpowers/matrix/windows-wine-debian-12.png.
#
# NOTE: Wine is not Windows. A pass here does not verify Windows behaviour.
#
# --image selects another Debian-based image for a newer Wine (default debian:12, Wine 8.0).
#
# Exit status: 0 pass, 1 fail, 2 setup error.
set -euo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_WINDOWS="$ROOT_DIR/dist/windows"
VERIFY_DIR="$ROOT_DIR/packaging/verify"
OUT_DIR="$ROOT_DIR/.superpowers/matrix"
LOG_DIR="$OUT_DIR/logs"
IMAGE=debian:12
PORT=47781
CONTAINER_TIMEOUT=1500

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
            sed -n '2,15p' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *)
            die "unknown argument: $1"
            ;;
    esac
done

if [[ -z "$EXE_PATH" ]]; then
    if [[ -f "$DIST_WINDOWS/DeckHost.exe" ]]; then
        EXE_PATH="$DIST_WINDOWS/DeckHost.exe"
    elif [[ -f "$DIST_WINDOWS/Deck Host.exe" ]]; then
        EXE_PATH="$DIST_WINDOWS/Deck Host.exe"
    else
        die "no DeckHost.exe or 'Deck Host.exe' in $DIST_WINDOWS (pass --exe PATH)"
    fi
fi
[[ -f "$EXE_PATH" ]] || die "exe not found: $EXE_PATH"
EXE_DIR="$(cd -- "$(dirname -- "$EXE_PATH")" && pwd)"
EXE_NAME="$(basename -- "$EXE_PATH")"

command -v docker >/dev/null 2>&1 || die "docker is not installed"
docker info >/dev/null 2>&1 || die "the Docker daemon is not reachable"

mkdir -p "$LOG_DIR"
CNAME="deck-matrix-wine-$$"
cleanup() {
    docker rm -f "$CNAME" >/dev/null 2>&1 || true
}
trap cleanup EXIT
trap 'exit 130' INT TERM

echo "Wine smoke run: $EXE_NAME in $IMAGE"
echo "NOTE: Wine is not Windows; this does not verify Windows behaviour."

PULL_LOG="$LOG_DIR/windows-wine-pull.log"
if ! docker pull "$IMAGE" >"$PULL_LOG" 2>&1; then
    echo "FAIL    $IMAGE  windows-wine  image pull failed (see $PULL_LOG)"
    exit 1
fi
DIGEST="$(docker image inspect --format '{{index .RepoDigests 0}}' "$IMAGE" 2>/dev/null || echo unknown)"

SLUG="$(printf '%s' "$IMAGE" | tr '/:' '--')"
LOG="$LOG_DIR/windows-wine-$SLUG.log"
set +e
timeout "$CONTAINER_TIMEOUT" docker run --rm --name "$CNAME" \
    -v "$EXE_DIR:/dist:ro" \
    -v "$VERIFY_DIR:/verify:ro" \
    -v "$OUT_DIR:/out" \
    -v "deck-matrix-$(printf '%s' "$IMAGE" | tr '/:' '--')-wine-cache:/var/cache/apt/archives" \
    -e DECK_WINE_EXE="/dist/$EXE_NAME" \
    -e DECK_WINE_PORT="$PORT" \
    -e DECK_WINE_SLUG="$SLUG" \
    "$IMAGE" /bin/sh /verify/run-wine-in-container.sh >"$LOG" 2>&1
RC=$?
set -e

LINE="$(grep '^RESULT|windows-wine|' "$LOG" | tail -n 1 || true)"
if [[ -z "$LINE" ]]; then
    STATUS=FAIL
    REASON="container exited with status $RC without a result (see $LOG)"
else
    STATUS="$(printf '%s' "$LINE" | cut -d'|' -f3)"
    REASON="$(printf '%s' "$LINE" | cut -d'|' -f4-)"
fi

ROW="$(printf '%-7s %-18s %-14s %s' "$STATUS" "$IMAGE" "windows-wine" "$REASON")"
echo "$ROW"
{
    echo "Wine smoke, $(date +%Y-%m-%d)"
    echo "Exe: $EXE_NAME (image $IMAGE, digest $DIGEST)"
    echo "NOTE: Wine is not Windows; this does not verify Windows behaviour."
    echo "$ROW"
} >"$OUT_DIR/windows-wine-$SLUG-summary.txt"
echo "Summary written to $OUT_DIR/windows-wine-$SLUG-summary.txt"

[[ "$STATUS" == PASS ]] || exit 1
exit 0
