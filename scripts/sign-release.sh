#!/usr/bin/env bash
# Build SHA256SUMS and SHA256SUMS.sig for one release directory.
#
# Usage: scripts/sign-release.sh DIR VERSION KEY.pem
#   DIR      directory that holds exactly the release assets (names below)
#   VERSION  X.Y.Z or X.Y.Z-suffix, exactly as in the VERSION file and the tag without "v"
#   KEY.pem  private key PEM (UPDATE_SIGNING_KEY in CI; a throwaway key in dry runs)
#
# Asset names are fixed. The Android APK is either OpenDeck-android.apk (signed with the
# release keystore) or OpenDeck-android-debug-signed.apk (no keystore); exactly one must exist.
# The signature is `openssl dgst -sha256 -sign KEY SHA256SUMS`, which writes DER ECDSA.
set -euo pipefail

if [[ $# -ne 3 ]]; then
    echo "Usage: scripts/sign-release.sh DIR VERSION KEY.pem" >&2
    exit 2
fi
DIR="$1"
VERSION="$2"
KEY="$3"
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; then
    echo "ERROR: VERSION must be X.Y.Z or X.Y.Z-suffix: $VERSION" >&2
    exit 2
fi
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

required=(
    "DeckHost-x86_64.AppImage"
    "DeckHost-Setup.exe"
    "DeckHost.exe"
    "deck-host_${VERSION}_amd64.deb"
    "deck-host-${VERSION}-linux-x86_64.tar.gz"
)
apk=""
for candidate in OpenDeck-android.apk OpenDeck-android-debug-signed.apk; do
    if [[ -f "$DIR/$candidate" ]]; then
        if [[ -n "$apk" ]]; then
            echo "ERROR: more than one Android APK in $DIR" >&2
            exit 1
        fi
        apk="$candidate"
    fi
done
[[ -n "$apk" ]] || { echo "ERROR: no Android APK (OpenDeck-android.apk or OpenDeck-android-debug-signed.apk) in $DIR" >&2; exit 1; }

for name in "${required[@]}"; do
    [[ -f "$DIR/$name" ]] || { echo "ERROR: missing release asset: $name" >&2; exit 1; }
done
[[ -f "$KEY" ]] || { echo "ERROR: key not found" >&2; exit 1; }

(
    cd "$DIR"
    rm -f SHA256SUMS SHA256SUMS.sig
    sha256sum "${required[@]}" "$apk" > SHA256SUMS
    openssl dgst -sha256 -sign "$KEY" -out SHA256SUMS.sig SHA256SUMS
)
"$SCRIPT_DIR/verify-release-signature.sh" "$DIR" "$KEY"
