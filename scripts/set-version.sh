#!/usr/bin/env bash
# Single version source: the VERSION file (X.Y.Z, optional -suffix for pre-release builds).
#
# Usage:
#   scripts/set-version.sh X.Y.Z[-suffix]   write VERSION and every derived field
#   scripts/set-version.sh --check          exit 1 when any file disagrees with VERSION
#
# Files written or checked:
#   crates/{protocol,host,desktop}/Cargo.toml   package version
#   Cargo.lock                                   deck-* package versions (check only; run cargo to refresh)
#   android/app/build.gradle.kts                 versionName (full) and versionCode (M*10000 + m*100 + p)
#   web/public/js/version.js                     APP_VERSION
#   packaging/windows/deck-host.rc               FILEVERSION, PRODUCTVERSION, FileVersion, ProductVersion (numeric)
#   packaging/windows/installer.nsi              default VERSION define (numeric part is used by VIProductVersion)
#
# Set DECK_ROOT to operate on another checkout (used for testing a copy of the files).
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="${DECK_ROOT:-$(cd -- "$SCRIPT_DIR/.." && pwd)}"
VERSION_FILE="$ROOT_DIR/VERSION"
CARGO_FILES=(crates/protocol/Cargo.toml crates/host/Cargo.toml crates/desktop/Cargo.toml)
GRADLE_FILE=android/app/build.gradle.kts
JS_FILE=web/public/js/version.js
RC_FILE=packaging/windows/deck-host.rc
NSI_FILE=packaging/windows/installer.nsi
LOCK_FILE=Cargo.lock

usage() {
    echo "Usage: scripts/set-version.sh X.Y.Z[-suffix] | --check" >&2
    exit 2
}

valid_version() {
    [[ "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]
}

# Numeric core X.Y.Z of a version string.
core_of() { printf '%s\n' "${1%%-*}"; }

# Android versionCode: M*10000 + m*100 + p (0.1.0 gives 100). Requires minor and patch below 100.
version_code_of() {
    local core major minor patch
    core="$(core_of "$1")"
    IFS=. read -r major minor patch <<<"$core"
    if (( minor > 99 || patch > 99 )); then
        echo "ERROR: minor and patch must be below 100 for the Android versionCode" >&2
        exit 1
    fi
    printf '%d\n' $(( major * 10000 + minor * 100 + patch ))
}

# Readers: each prints the value currently stored in one file.
read_cargo() { awk -F'"' '/^version = "/ {print $2; exit}' "$ROOT_DIR/$1"; }
read_gradle_name() { awk -F'"' '/^[[:space:]]*versionName = "/ {print $2; exit}' "$ROOT_DIR/$GRADLE_FILE"; }
read_gradle_code() { awk '/^[[:space:]]*versionCode = / {print $3; exit}' "$ROOT_DIR/$GRADLE_FILE"; }
read_js() { sed -n 's/^export const APP_VERSION = "\(.*\)";$/\1/p' "$ROOT_DIR/$JS_FILE" | head -n 1; }
read_rc_numeric() { sed -n -E 's/^FILEVERSION[[:space:]]+([0-9]+),([0-9]+),([0-9]+),0$/\1.\2.\3/p' "$ROOT_DIR/$RC_FILE" | head -n 1; }
read_rc_string() { sed -n -E 's/^[[:space:]]*VALUE "FileVersion",[[:space:]]+"([^"]*)"$/\1/p' "$ROOT_DIR/$RC_FILE" | head -n 1; }
read_rc_product() { sed -n -E 's/^[[:space:]]*VALUE "ProductVersion",[[:space:]]+"([^"]*)"$/\1/p' "$ROOT_DIR/$RC_FILE" | head -n 1; }
read_nsi() { awk -F'"' '/^[[:space:]]*!define VERSION "/ {print $2; exit}' "$ROOT_DIR/$NSI_FILE"; }
read_lock() {
    # Prints "name version" for each deck-* package in Cargo.lock.
    [[ -f "$ROOT_DIR/$LOCK_FILE" ]] || return 0
    awk -F'"' '/^name = /{n=$2} /^version = /{ if (n ~ /^deck-/) print n, $2 }' "$ROOT_DIR/$LOCK_FILE"
}

check() {
    local want want_core code problems=0 f got name
    want="$(tr -d '[:space:]' < "$VERSION_FILE")"
    if ! valid_version "$want"; then
        echo "ERROR: VERSION is not X.Y.Z[-suffix]: '$want'" >&2
        exit 1
    fi
    want_core="$(core_of "$want")"
    want_code="$(version_code_of "$want")"
    expect() { # label expected actual
        if [[ "$2" != "$3" ]]; then
            echo "MISMATCH $1: expected '$2', found '${3:-<missing>}'" >&2
            problems=$((problems + 1))
        fi
    }
    for f in "${CARGO_FILES[@]}"; do expect "$f" "$want" "$(read_cargo "$f")"; done
    expect "$GRADLE_FILE versionName" "$want" "$(read_gradle_name)"
    expect "$GRADLE_FILE versionCode" "$want_code" "$(read_gradle_code)"
    expect "$JS_FILE APP_VERSION" "$want" "$(read_js)"
    expect "$RC_FILE FILEVERSION" "$want_core" "$(read_rc_numeric)"
    expect "$RC_FILE FileVersion" "$want_core.0" "$(read_rc_string)"
    expect "$RC_FILE ProductVersion" "$want_core.0" "$(read_rc_product)"
    expect "$NSI_FILE VERSION" "$want" "$(read_nsi)"
    if [[ -f "$ROOT_DIR/$LOCK_FILE" ]]; then
        while read -r name got; do
            expect "$LOCK_FILE $name" "$want" "$got"
        done < <(read_lock)
    fi
    if (( problems > 0 )); then
        echo "Version check failed ($problems mismatch(es)). Run scripts/set-version.sh $want, then cargo metadata to refresh Cargo.lock." >&2
        return 1
    fi
    echo "Version check passed: $want"
}

write_all() {
    local v="$1" core code f
    core="$(core_of "$v")"
    code="$(version_code_of "$v")"
    printf '%s\n' "$v" > "$VERSION_FILE"
    for f in "${CARGO_FILES[@]}"; do
        sed -i -E '0,/^version = "[^"]*"$/s//version = "'"$v"'"/' "$ROOT_DIR/$f"
    done
    sed -i -E "s/^([[:space:]]*)versionName = \"[^\"]*\"/\1versionName = \"$v\"/" "$ROOT_DIR/$GRADLE_FILE"
    sed -i -E "s/^([[:space:]]*)versionCode = [0-9]+/\1versionCode = $code/" "$ROOT_DIR/$GRADLE_FILE"
    mkdir -p "$(dirname -- "$ROOT_DIR/$JS_FILE")"
    {
        printf '// Written by scripts/set-version.sh from the VERSION file. Do not edit by hand.\n'
        printf 'export const APP_VERSION = "%s";\n' "$v"
    } > "$ROOT_DIR/$JS_FILE"
    sed -i -E "s/^(FILEVERSION[[:space:]]+)[0-9]+,[0-9]+,[0-9]+,0\$/\1$(tr . , <<<"$core"),0/" "$ROOT_DIR/$RC_FILE"
    sed -i -E "s/^(PRODUCTVERSION[[:space:]]+)[0-9]+,[0-9]+,[0-9]+,0\$/\1$(tr . , <<<"$core"),0/" "$ROOT_DIR/$RC_FILE"
    sed -i -E "s/^([[:space:]]*VALUE \"FileVersion\",[[:space:]]+)\"[^\"]*\"/\1\"$core.0\"/" "$ROOT_DIR/$RC_FILE"
    sed -i -E "s/^([[:space:]]*VALUE \"ProductVersion\",[[:space:]]+)\"[^\"]*\"/\1\"$core.0\"/" "$ROOT_DIR/$RC_FILE"
    sed -i -E "s/^(  !define VERSION \")[^\"]*\"/\1$v\"/" "$ROOT_DIR/$NSI_FILE"
    sed -i -E "s/-DVERSION=[^ ]+/-DVERSION=$v/" "$ROOT_DIR/$NSI_FILE"
}

[[ $# -eq 1 ]] || usage
case "$1" in
    --check)
        check
        ;;
    -h|--help)
        usage
        ;;
    *)
        if ! valid_version "$1"; then
            echo "ERROR: version must look like X.Y.Z or X.Y.Z-suffix: '$1'" >&2
            exit 2
        fi
        write_all "$1"
        echo "Set version to $1 in VERSION and derived files."
        echo "Next: cargo metadata --format-version 1 >/dev/null (refreshes Cargo.lock), then scripts/set-version.sh --check."
        # The lock file is not written here; --check reports it until cargo refreshes it.
        check || true
        ;;
esac
