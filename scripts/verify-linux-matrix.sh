#!/usr/bin/env bash
# Runs the Linux artifacts in dist/linux on distro images and prints one PASS,
# FAIL or SKIPPED line per (distro, artifact), then a summary.
#
#   scripts/verify-linux-matrix.sh [--distro IMAGE]... [--artifact portable|appimage|deb|tarball]...
#
# One container per distro, started without --privileged. dist/linux is mounted
# read-only at /dist, packaging/verify read-only at /verify, and .superpowers/matrix
# writable at /out (screenshots land there as <distro-slug>-<artifact>.png).
# Each container installs the desktop runtime plus a virtual display (Xvfb with
# software GL), then runs the artifacts as an unprivileged user on 127.0.0.1 ports
# from 47701 upward. The host's own DrawerDeck on 47653 is never touched.
#
# The Wayland attempt (headless weston) runs on ubuntu:24.04 and fedora:latest when
# the portable binary is selected. It is best effort: its result is reported but
# never changes the exit status.
#
# Exit status: 0 when every required row passed or was skipped, 1 when one failed,
# 2 for usage or setup errors.
set -euo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_LINUX="$ROOT_DIR/dist/linux"
VERIFY_DIR="$ROOT_DIR/packaging/verify"
OUT_DIR="$ROOT_DIR/.superpowers/matrix"
LOG_DIR="$OUT_DIR/logs"
SUMMARY_FILE="$OUT_DIR/matrix-summary.txt"
DEFAULT_DISTROS=(ubuntu:20.04 ubuntu:22.04 ubuntu:24.04 debian:11 debian:12 fedora:latest opensuse/leap:15.6 archlinux:latest)
DEFAULT_ARTIFACTS=(portable appimage deb tarball)
WAYLAND_DISTROS=(ubuntu:24.04 fedora:latest)
PORT_BASE=47701
PORT_STEP=10
CONTAINER_TIMEOUT=1500

usage() {
    cat <<USAGE
Usage: scripts/verify-linux-matrix.sh [--distro IMAGE]... [--artifact NAME]...

  --distro IMAGE     Docker image to test (repeatable). Default: ${DEFAULT_DISTROS[*]}
  --artifact NAME    portable, appimage, deb or tarball (repeatable). Default: all four
  -h, --help         Show this help

Needs dist/linux from scripts/build-linux-portable.sh and a running Docker daemon.
Logs and screenshots go to .superpowers/matrix/ (untracked).
USAGE
}

die() {
    echo "verify-linux-matrix: $1" >&2
    exit 2
}

DISTROS=()
ARTIFACTS=()
while [[ $# -gt 0 ]]; do
    case "$1" in
        --distro)
            [[ $# -ge 2 ]] || die "--distro needs an image name"
            DISTROS+=("$2")
            shift 2
            ;;
        --distro=*)
            DISTROS+=("${1#--distro=}")
            shift
            ;;
        --artifact)
            [[ $# -ge 2 ]] || die "--artifact needs a name"
            ARTIFACTS+=("$2")
            shift 2
            ;;
        --artifact=*)
            ARTIFACTS+=("${1#--artifact=}")
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            usage >&2
            die "unknown argument: $1"
            ;;
    esac
done
if [[ ${#DISTROS[@]} -eq 0 ]]; then
    DISTROS=("${DEFAULT_DISTROS[@]}")
fi
if [[ ${#ARTIFACTS[@]} -eq 0 ]]; then
    ARTIFACTS=("${DEFAULT_ARTIFACTS[@]}")
fi
for a in "${ARTIFACTS[@]}"; do
    case "$a" in
        portable|appimage|deb|tarball) ;;
        *) die "unknown artifact: $a" ;;
    esac
done

command -v docker >/dev/null 2>&1 || die "docker is not installed"
docker info >/dev/null 2>&1 || die "the Docker daemon is not reachable"
[[ -f "$VERIFY_DIR/run-in-container.sh" ]] || die "missing $VERIFY_DIR/run-in-container.sh"

shopt -s nullglob
DEB_FILES=("$DIST_LINUX"/drawerdeck_*_amd64.deb)
TARBALL_FILES=("$DIST_LINUX"/drawerdeck-*-linux-x86_64.tar.gz)
shopt -u nullglob
DEB_NAME=""
TARBALL_NAME=""
[[ ${#DEB_FILES[@]} -gt 0 ]] && DEB_NAME="$(basename "${DEB_FILES[-1]}")"
[[ ${#TARBALL_FILES[@]} -gt 0 ]] && TARBALL_NAME="$(basename "${TARBALL_FILES[-1]}")"

for a in "${ARTIFACTS[@]}"; do
    case "$a" in
        portable) [[ -f "$DIST_LINUX/drawerdeck" ]] || die "missing $DIST_LINUX/drawerdeck (run scripts/build-linux-portable.sh)" ;;
        appimage) [[ -f "$DIST_LINUX/DrawerDeck-x86_64.AppImage" ]] || die "missing $DIST_LINUX/DrawerDeck-x86_64.AppImage (run scripts/build-linux-portable.sh)" ;;
        deb) [[ -n "$DEB_NAME" ]] || die "no drawerdeck_*_amd64.deb in $DIST_LINUX (run scripts/build-linux-portable.sh)" ;;
        tarball) [[ -n "$TARBALL_NAME" ]] || die "no drawerdeck-*-linux-x86_64.tar.gz in $DIST_LINUX (run scripts/build-linux-portable.sh)" ;;
    esac
done

mkdir -p "$LOG_DIR"
CONTAINERS=()
ROWS=()
DIGESTS=()
FAILURES=0

cleanup() {
    local c
    for c in "${CONTAINERS[@]+"${CONTAINERS[@]}"}"; do
        docker rm -f "$c" >/dev/null 2>&1 || true
    done
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# record STATUS DISTRO ARTIFACT REASON
record() {
    local line
    line="$(printf '%-7s %-18s %-18s %s' "$1" "$2" "$3" "$4")"
    ROWS+=("$line")
    echo "$line"
    if [[ "$1" == FAIL && "$3" != portable-wayland ]]; then
        FAILURES=$((FAILURES + 1))
    fi
}

cache_mounts() {
    local slug="$1" family="$2"
    case "$family" in
        apt) echo "-v deck-matrix-${slug}-apt:/var/cache/apt/archives" ;;
        dnf) echo "-v deck-matrix-${slug}-dnf:/var/cache/libdnf5 -v deck-matrix-${slug}-dnf4:/var/cache/dnf" ;;
        zypper) echo "-v deck-matrix-${slug}-zypp:/var/cache/zypp" ;;
        pacman) echo "-v deck-matrix-${slug}-pacman:/var/cache/pacman/pkg" ;;
    esac
}

# contains NEEDLE ITEM...: succeeds when NEEDLE equals one of the items.
contains() {
    local needle="$1" item
    shift
    for item in "$@"; do
        [[ "$item" == "$needle" ]] && return 0
    done
    return 1
}

run_distro() {
    local index="$1" distro="$2"
    local slug family wayland port log pull_log cname rc digest mounts artifact
    local -a run_artifacts=() expected=() cache=()
    local -A seen=()

    slug="$(printf '%s' "$distro" | tr '/:' '--')"
    case "$distro" in
        ubuntu:*|debian:*) family=apt ;;
        fedora:*) family=dnf ;;
        opensuse/leap:*) family=zypper ;;
        archlinux:*) family=pacman ;;
        *)
            for artifact in "${ARTIFACTS[@]}"; do
                record FAIL "$distro" "$artifact" "no package family known for this image"
            done
            return
            ;;
    esac

    run_artifacts=("${ARTIFACTS[@]}")
    wayland=0
    if contains "$distro" "${WAYLAND_DISTROS[@]}" && contains portable "${ARTIFACTS[@]}"; then
        wayland=1
    fi
    expected=("${run_artifacts[@]}")
    [[ "$wayland" -eq 1 ]] && expected+=(portable-wayland)

    pull_log="$LOG_DIR/$slug-pull.log"
    if ! docker pull "$distro" >"$pull_log" 2>&1; then
        for artifact in "${expected[@]}"; do
            record FAIL "$distro" "$artifact" "image pull failed (see $pull_log)"
        done
        return
    fi
    digest="$(docker image inspect --format '{{index .RepoDigests 0}}' "$distro" 2>/dev/null || echo unknown)"
    DIGESTS+=("$distro $digest")

    port=$((PORT_BASE + index * PORT_STEP))
    log="$LOG_DIR/$slug.log"
    cname="deck-matrix-${slug}-$$"
    mounts="$(cache_mounts "$slug" "$family")"
    # shellcheck disable=SC2206
    cache=($mounts)
    CONTAINERS+=("$cname")

    set +e
    timeout "$CONTAINER_TIMEOUT" docker run --rm --name "$cname" \
        -v "$DIST_LINUX:/dist:ro" \
        -v "$VERIFY_DIR:/verify:ro" \
        -v "$OUT_DIR:/out" \
        "${cache[@]}" \
        -e DECK_MATRIX_DISTRO="$distro" \
        -e DECK_MATRIX_SLUG="$slug" \
        -e DECK_MATRIX_FAMILY="$family" \
        -e DECK_MATRIX_ARTIFACTS="${run_artifacts[*]}" \
        -e DECK_MATRIX_WAYLAND="$wayland" \
        -e DECK_MATRIX_PORT_BASE="$port" \
        -e DECK_MATRIX_DEB="$DEB_NAME" \
        -e DECK_MATRIX_TARBALL="$TARBALL_NAME" \
        "$distro" /bin/sh /verify/run-in-container.sh >"$log" 2>&1
    rc=$?
    set -e

    while IFS='|' read -r tag art status reason; do
        [[ "$tag" == RESULT ]] || continue
        seen["$art"]=1
        record "$status" "$distro" "$art" "$reason"
    done < <(grep '^RESULT|' "$log" || true)

    for artifact in "${expected[@]}"; do
        if [[ -z "${seen[$artifact]:-}" ]]; then
            if [[ "$rc" -eq 124 ]]; then
                record FAIL "$distro" "$artifact" "container timed out after ${CONTAINER_TIMEOUT}s (see $log)"
            else
                record FAIL "$distro" "$artifact" "container exited with status $rc without a result (see $log)"
            fi
        fi
    done
}

echo "Linux matrix: ${#DISTROS[@]} distro(s), artifacts: ${ARTIFACTS[*]}"
for i in "${!DISTROS[@]}"; do
    run_distro "$i" "${DISTROS[$i]}"
done

PASS_COUNT=0
FAIL_COUNT=0
SKIP_COUNT=0
for row in "${ROWS[@]}"; do
    case "$row" in
        PASS*) PASS_COUNT=$((PASS_COUNT + 1)) ;;
        FAIL*) FAIL_COUNT=$((FAIL_COUNT + 1)) ;;
        SKIPPED*) SKIP_COUNT=$((SKIP_COUNT + 1)) ;;
    esac
done

{
    echo "Linux distro matrix, $(date +%Y-%m-%d)"
    echo "Artifacts: ${ARTIFACTS[*]}"
    echo
    printf '%s\n' "${ROWS[@]}"
    echo
    echo "Summary: $PASS_COUNT PASS, $FAIL_COUNT FAIL, $SKIP_COUNT SKIPPED (required failures: $FAILURES)"
    echo
    echo "Image digests:"
    printf '  %s\n' "${DIGESTS[@]+"${DIGESTS[@]}"}"
} >"$SUMMARY_FILE"

echo
echo "Summary: $PASS_COUNT PASS, $FAIL_COUNT FAIL, $SKIP_COUNT SKIPPED (required failures: $FAILURES)"
echo "Summary written to $SUMMARY_FILE"

if [[ "$FAILURES" -gt 0 ]]; then
    exit 1
fi
exit 0
