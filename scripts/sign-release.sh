#!/usr/bin/env bash
# Build SHA256SUMS and SHA256SUMS.sig for one release directory.
#
# Usage: scripts/sign-release.sh DIR VERSION KEY.pem
#   DIR      directory with the files the build makes (names in release-files.sh)
#   VERSION  X.Y.Z or X.Y.Z-suffix, exactly as in the VERSION file and the tag without "v"
#   KEY.pem  private key PEM (UPDATE_SIGNING_KEY in CI; a throwaway key in dry runs)
#
# Asset names come from release-files.sh. The copies under the 0.1.x names are made here,
# byte for byte, and every name is listed in the signed SHA256SUMS. The signature is `openssl dgst -sha256 -sign KEY SHA256SUMS`, which writes DER ECDSA.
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

# The file list lives in release-files.sh: the names the build makes, and the copies
# under the 0.1.x names that older apps look for.
# shellcheck source=release-files.sh
source "$SCRIPT_DIR/release-files.sh"
names=()
built=()
copies=()
while read -r name source; do
    names+=("$name")
    if [[ -n "$source" ]]; then
        copies+=("$name $source")
    else
        built+=("$name")
    fi
done < <(release_files "$VERSION")
for name in "${built[@]}"; do
    [[ -f "$DIR/$name" ]] || { echo "ERROR: missing release asset: $name" >&2; exit 1; }
done
[[ -f "$KEY" ]] || { echo "ERROR: key not found" >&2; exit 1; }

(
    cd "$DIR"
    rm -f SHA256SUMS SHA256SUMS.sig
    for pair in "${copies[@]}"; do
        read -r name source <<<"$pair"
        cp -f "$source" "$name"
    done
    sha256sum "${names[@]}" > SHA256SUMS
    openssl dgst -sha256 -sign "$KEY" -out SHA256SUMS.sig SHA256SUMS
)
"$SCRIPT_DIR/verify-release-signature.sh" "$DIR" "$KEY"
