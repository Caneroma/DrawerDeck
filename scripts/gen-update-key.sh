#!/usr/bin/env bash
# Generate the ECDSA P-256 key pair that signs release checksums (SHA256SUMS.sig).
#
# Usage: scripts/gen-update-key.sh --out PATH [--force]
#   --out PATH   where to write the private key PEM (must be outside this repository)
#   --force      overwrite an existing key file (the old key then stops verifying old releases)
#
# Writes PATH (private key, mode 600) and PATH.pub.pem (public key). Prints the public key
# PEM so it can be pasted into the app's embedded trust anchor, and the secret step for CI.
# Keep the private key out of git: store it in the UPDATE_SIGNING_KEY repository secret
# (the full PEM text) and in a password manager. Never commit it.
set -euo pipefail

usage() {
    echo "Usage: scripts/gen-update-key.sh --out PATH [--force]" >&2
    exit 2
}

OUT=""
FORCE=0
while [[ $# -gt 0 ]]; do
    case "$1" in
        --out) [[ $# -ge 2 ]] || usage; OUT="$2"; shift 2 ;;
        --force) FORCE=1; shift ;;
        -h|--help) usage ;;
        *) echo "ERROR: unknown argument: $1" >&2; usage ;;
    esac
done
[[ -n "$OUT" ]] || usage

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"
OUT_ABS="$(mkdir -p -- "$(dirname -- "$OUT")" && cd -- "$(dirname -- "$OUT")" && pwd)/$(basename -- "$OUT")"
case "$OUT_ABS" in
    "$ROOT_DIR"|"$ROOT_DIR"/*)
        echo "ERROR: refusing to write a private key inside the repository: $OUT_ABS" >&2
        exit 1
        ;;
esac

if [[ -e "$OUT_ABS" && "$FORCE" -ne 1 ]]; then
    echo "ERROR: $OUT_ABS already exists; pass --force to replace it" >&2
    exit 1
fi

umask 077
openssl ecparam -name prime256v1 -genkey -noout -out "$OUT_ABS"
chmod 600 "$OUT_ABS"
openssl pkey -in "$OUT_ABS" -pubout -out "$OUT_ABS.pub.pem"

echo "Private key: $OUT_ABS (mode 600, not in git)"
echo "Public key:  $OUT_ABS.pub.pem"
echo
echo "Public key PEM (embed in the app as the update trust anchor):"
cat "$OUT_ABS.pub.pem"
echo
echo "CI secret: store the full contents of the private key as UPDATE_SIGNING_KEY."
