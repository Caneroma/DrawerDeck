#!/usr/bin/env bash
# Dry run of the release asset pipeline, locally, with a throwaway signing key.
#
# Builds the same artifacts the release workflow builds (desktop via scripts/build-desktop.sh,
# Android debug APK), stages them under the release names, writes SHA256SUMS, signs it with
# a throwaway key, and verifies the result the way the app does. Nothing is pushed or published.
#
# Usage:
#   scripts/release-dry-run.sh               build everything, then stage, sign and verify
#   scripts/release-dry-run.sh --skip-build  stage, sign and verify artifacts already in dist/
#
# Output: dist/release-dry-run/ (untracked). The throwaway key is generated in a temporary
# directory outside the repository, not in dist/; neither is a release key. Delete both when
# done. Set DECK_ROOT to run against another checkout.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="${DECK_ROOT:-$(cd -- "$SCRIPT_DIR/.." && pwd)}"
SKIP_BUILD=0
case "${1:-}" in
    "") ;;
    --skip-build) SKIP_BUILD=1 ;;
    -h|--help) sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "ERROR: unknown argument: $1" >&2; exit 2 ;;
esac

VERSION="$(tr -d '[:space:]' < "$ROOT_DIR/VERSION")"
OUT="$ROOT_DIR/dist/release-dry-run"
ASSETS="$OUT/assets"

if [[ "$SKIP_BUILD" -eq 0 ]]; then
    echo "==> Desktop artifacts (Linux portable pipeline, Windows exe and installer)"
    (cd "$ROOT_DIR" && ./scripts/build-desktop.sh --no-smoke)
    echo "==> Android debug APK (no keystore in a dry run)"
    (cd "$ROOT_DIR/android" && ./gradlew :app:assembleDebug --no-daemon)
fi

APK_SRC="$ROOT_DIR/android/app/build/outputs/apk/debug/app-debug.apk"
rm -rf "$ASSETS"
mkdir -p "$ASSETS"
stage() { # source name
    [[ -f "$1" ]] || { echo "ERROR: missing build output: $1" >&2; exit 1; }
    cp "$1" "$ASSETS/$2"
}
stage "$ROOT_DIR/dist/linux/DeckHost-x86_64.AppImage" "DeckHost-x86_64.AppImage"
stage "$ROOT_DIR/dist/windows/DeckHost-Setup.exe" "DeckHost-Setup.exe"
stage "$ROOT_DIR/dist/windows/DeckHost.exe" "DeckHost.exe"
stage "$ROOT_DIR/dist/linux/deck-host_${VERSION}_amd64.deb" "deck-host_${VERSION}_amd64.deb"
stage "$ROOT_DIR/dist/linux/deck-host-${VERSION}-linux-x86_64.tar.gz" "deck-host-${VERSION}-linux-x86_64.tar.gz"
stage "$APK_SRC" "OpenDeck-android-debug-signed.apk"

KEY_DIR="$(mktemp -d)"
KEY="$KEY_DIR/throwaway-key.pem"
"$SCRIPT_DIR/gen-update-key.sh" --out "$KEY" >/dev/null
"$SCRIPT_DIR/sign-release.sh" "$ASSETS" "$VERSION" "$KEY"

echo
echo "==> Dry run complete for $VERSION"
echo "Assets and signatures: $ASSETS"
echo "Throwaway key (not a release key, temporary directory outside the repository): $KEY"
