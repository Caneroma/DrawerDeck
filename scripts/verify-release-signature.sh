#!/usr/bin/env bash
# Verify a release directory the same way the app does.
#
# Usage: scripts/verify-release-signature.sh DIR KEY.pem
#   DIR      directory holding SHA256SUMS, SHA256SUMS.sig and the assets it names
#   KEY.pem  the public key PEM, or the private key PEM (its public half is derived)
#
# Checks, in order:
#   1. SHA256SUMS.sig is a valid ECDSA P-256 SHA-256 signature over the SHA256SUMS bytes.
#      Format: DER, as written by `openssl dgst -sha256 -sign key.pem SHA256SUMS`.
#      The app also accepts a raw 64-byte r||s signature; this script checks DER only.
#   2. Every file listed in SHA256SUMS exists in DIR and has the listed SHA-256.
set -euo pipefail

if [[ $# -ne 2 ]]; then
    echo "Usage: scripts/verify-release-signature.sh DIR KEY.pem" >&2
    exit 2
fi
DIR="$1"
KEY="$2"
[[ -f "$DIR/SHA256SUMS" && -f "$DIR/SHA256SUMS.sig" ]] || { echo "ERROR: SHA256SUMS or SHA256SUMS.sig missing in $DIR" >&2; exit 1; }
[[ -f "$KEY" ]] || { echo "ERROR: key not found: $KEY" >&2; exit 1; }

PUB="$(mktemp)"
trap 'rm -f "$PUB"' EXIT
if grep -q 'PRIVATE KEY' "$KEY"; then
    openssl pkey -in "$KEY" -pubout -out "$PUB"
else
    cp "$KEY" "$PUB"
fi

if openssl dgst -sha256 -verify "$PUB" -signature "$DIR/SHA256SUMS.sig" "$DIR/SHA256SUMS" >/dev/null 2>&1; then
    echo "Signature OK: SHA256SUMS"
else
    echo "ERROR: SHA256SUMS.sig does not verify against SHA256SUMS" >&2
    exit 1
fi

cd "$DIR"
sha256sum -c --strict SHA256SUMS
echo "Checksums OK: $(wc -l < SHA256SUMS | tr -d ' ') file(s)"
