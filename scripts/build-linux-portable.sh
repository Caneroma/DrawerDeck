#!/usr/bin/env bash
# Build the portable x86_64 Linux Deck Host desktop artifacts.
#
#   dist/linux/deck-host                       portable GUI binary (stripped), built in Debian 11 (glibc 2.31)
#   dist/linux/Deck Host-x86_64.AppImage       one-file AppImage wrapping the portable binary
#   dist/linux/Deck Host-x86_64.AppImage.sha256
#
# The binary is compiled inside Docker using packaging/linux/Dockerfile.build so
# it links only GLIBC symbols <= 2.31 (Ubuntu 20.04+, Debian 11+, RHEL/Rocky/Alma 9+,
# Mint 21+, Fedora, Arch/Manjaro, openSUSE Leap 15.5+ x86_64 with X11/Wayland+OpenGL).
# Docker caches live in the named volumes deck-portable-registry and
# deck-portable-target (not in the repo). appimagetool is downloaded and
# extracted under ${XDG_CACHE_HOME:-$HOME/.cache}/deck-build/, never in the repo.
#
# Usage: ./scripts/build-linux-portable.sh [--no-appimage] [--appimage-only]
#                                         [--rebuild-image] [--no-smoke]
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT_DIR"

DIST_LINUX="$ROOT_DIR/dist/linux"
BIN="$DIST_LINUX/deck-host"

IMAGE_NAME="${DECK_DOCKER_IMAGE:-deck-linux-portable-builder}"
DOCKERFILE="$ROOT_DIR/packaging/linux/Dockerfile.build"
BUILD_CTX="$ROOT_DIR/packaging/linux"
REGISTRY_VOLUME="${DECK_CARGO_REGISTRY_VOLUME:-deck-portable-registry}"
TARGET_VOLUME="${DECK_CARGO_TARGET_VOLUME:-deck-portable-target}"
MAX_GLIBC="2.31"

APPIMAGE_NAME="Deck Host-x86_64.AppImage"
APPIMAGE_PATH="$DIST_LINUX/$APPIMAGE_NAME"
APPIMAGE_SHA="$APPIMAGE_PATH.sha256"
APPIMAGETOOL_URL="https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
APPIMAGE_RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64"
CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/deck-build"
APPIMAGETOOL_TOOL="$CACHE_DIR/appimagetool-x86_64.AppImage"
APPIMAGETOOL_DIR="$CACHE_DIR/appimagetool-x86_64"
APPIMAGETOOL_RUN="$APPIMAGETOOL_DIR/squashfs-root/AppRun"
APPIMAGE_RUNTIME="$CACHE_DIR/runtime-x86_64"
APPIMAGE_WORK="$ROOT_DIR/target/appimage"
APPDIR="$APPIMAGE_WORK/DeckHost.AppDir"

NO_APPIMAGE=0
APPIMAGE_ONLY=0
REBUILD_IMAGE=0
RUN_SMOKE="${DECK_SMOKE_LAUNCH:-1}"

usage() {
    cat <<EOF
Usage: ./scripts/build-linux-portable.sh [options]

Builds the portable Linux x86_64 desktop binary in a Debian 11 (glibc 2.31)
Docker container and packages it as an AppImage.

Options:
  --no-appimage     Build/verify only dist/linux/deck-host; skip the AppImage
  --appimage-only   Rebuild only the AppImage from the existing dist/linux/deck-host
  --rebuild-image   Rebuild the Docker image without cache
  --no-smoke         Skip the GUI launch smoke test (also DECK_SMOKE_LAUNCH=0)
  -h, --help        Show this help

Outputs (gitignored):
  dist/linux/deck-host
  dist/linux/$APPIMAGE_NAME
  dist/linux/$APPIMAGE_NAME.sha256

Docker caches: named volumes $REGISTRY_VOLUME and $TARGET_VOLUME.
appimagetool/AppImage runtime cache: $CACHE_DIR (outside the repo).
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --no-appimage) NO_APPIMAGE=1 ;;
        --appimage-only) APPIMAGE_ONLY=1 ;;
        --rebuild-image) REBUILD_IMAGE=1 ;;
        --no-smoke) RUN_SMOKE=0 ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "ERROR: unknown argument: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
    shift
done

if [[ "$NO_APPIMAGE" -eq 1 && "$APPIMAGE_ONLY" -eq 1 ]]; then
    echo "ERROR: --no-appimage and --appimage-only cannot be combined" >&2
    exit 2
fi

# Print the highest GLIBC_x.y[.z] symbol version required by an ELF binary.
max_glibc_version() {
    local file="$1" versions
    versions="$(objdump -T "$file" 2>/dev/null \
        | grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' \
        | sed 's/^GLIBC_//' \
        | sort -uV)"
    if [[ -z "$versions" ]]; then
        return 1
    fi
    printf '%s\n' "$versions" | tail -n 1
}

# Succeeds when version $1 is strictly greater than version $2 (version sort).
version_gt() {
    [[ "$1" != "$2" && "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" == "$1" ]]
}

verify_portable_binary() {
    local bin="$1" max
    if [[ ! -x "$bin" ]]; then
        echo "ERROR: portable binary missing or not executable: $bin" >&2
        return 1
    fi
    if ! command -v objdump >/dev/null 2>&1; then
        echo "ERROR: objdump (binutils) is required to verify the GLIBC symbol ceiling" >&2
        return 1
    fi
    max="$(max_glibc_version "$bin")" || {
        echo "ERROR: could not read GLIBC symbol versions from $bin" >&2
        return 1
    }
    echo "==> GLIBC symbol ceiling: GLIBC_$max (limit for portable build: GLIBC_$MAX_GLIBC)"
    if version_gt "$max" "$MAX_GLIBC"; then
        echo "ERROR: $bin requires GLIBC_$max, higher than the portable limit GLIBC_$MAX_GLIBC" >&2
        echo "       The binary was probably built on the host or with a newer base image." >&2
        return 1
    fi
}

ensure_docker_image() {
    local need_build=0 image_epoch dockerfile_epoch
    if [[ "$REBUILD_IMAGE" -eq 1 ]]; then
        need_build=1
    elif ! docker image inspect "$IMAGE_NAME" >/dev/null 2>&1; then
        need_build=1
    else
        image_epoch="$(date -d "$(docker image inspect -f '{{.Created}}' "$IMAGE_NAME")" +%s 2>/dev/null || echo 0)"
        dockerfile_epoch="$(stat -c %Y "$DOCKERFILE")"
        if [[ "$dockerfile_epoch" -gt "$image_epoch" ]]; then
            need_build=1
            echo "==> packaging/linux/Dockerfile.build changed since the image was built"
        fi
    fi
    if [[ "$need_build" -eq 1 ]]; then
        local start=$SECONDS extra=()
        if [[ "$REBUILD_IMAGE" -eq 1 ]]; then
            extra+=(--no-cache)
        fi
        echo "==> docker build -t $IMAGE_NAME -f packaging/linux/Dockerfile.build packaging/linux"
        docker build "${extra[@]}" -f "$DOCKERFILE" -t "$IMAGE_NAME" "$BUILD_CTX"
        echo "==> Docker image built in $((SECONDS - start))s"
    else
        echo "==> Docker image $IMAGE_NAME is up to date"
    fi
    docker volume create "$REGISTRY_VOLUME" >/dev/null
    docker volume create "$TARGET_VOLUME" >/dev/null
}

build_portable_binary() {
    if ! command -v docker >/dev/null 2>&1; then
        echo "ERROR: docker is required for the portable Linux build." >&2
        echo "       Install/start Docker, or use './scripts/build-desktop.sh --host-linux-build'" >&2
        echo "       (host build links this machine's newer glibc and is not portable)." >&2
        exit 1
    fi
    if ! docker info >/dev/null 2>&1; then
        echo "ERROR: cannot talk to the Docker daemon. Is it running and is this user in the docker group?" >&2
        exit 1
    fi

    ensure_docker_image

    mkdir -p "$DIST_LINUX"
    echo "==> docker run: cargo build --release --locked -p deck-desktop (Debian 11, glibc 2.31)"
    local start=$SECONDS
    docker run --rm \
        -e HOST_UID="$(id -u)" \
        -e HOST_GID="$(id -g)" \
        -v "$ROOT_DIR:/work" \
        -v "$REGISTRY_VOLUME:/usr/local/cargo/registry" \
        -v "$TARGET_VOLUME:/target" \
        -v "$DIST_LINUX:/out/linux" \
        "$IMAGE_NAME"
    echo "==> Container build finished in $((SECONDS - start))s"

    if [[ ! -f "$BIN" ]]; then
        echo "ERROR: container finished but $BIN was not produced" >&2
        exit 1
    fi
    if [[ "$(stat -c %u "$BIN")" != "$(id -u)" || "$(stat -c %g "$BIN")" != "$(id -g)" ]]; then
        echo "ERROR: $BIN is not owned by $(id -un):$(id -gn)" >&2
        exit 1
    fi
    echo "==> $(file -b "$BIN")"
    verify_portable_binary "$BIN"
}

ensure_appimagetool() {
    mkdir -p "$CACHE_DIR"
    if [[ ! -s "$APPIMAGETOOL_TOOL" ]]; then
        echo "==> downloading appimagetool to $APPIMAGETOOL_TOOL"
        local tmp="$APPIMAGETOOL_TOOL.download.$$"
        if ! curl -fL --retry 3 --retry-delay 2 -o "$tmp" "$APPIMAGETOOL_URL"; then
            rm -f "$tmp"
            echo "ERROR: could not download appimagetool from $APPIMAGETOOL_URL" >&2
            return 1
        fi
        chmod 0755 "$tmp"
        mv -f "$tmp" "$APPIMAGETOOL_TOOL"
    fi
    chmod 0755 "$APPIMAGETOOL_TOOL"
    if [[ ! -x "$APPIMAGETOOL_RUN" ]]; then
        # Run the tool's own AppImage runtime in extract mode so the host does not
        # need FUSE (and nothing is installed system-wide).
        echo "==> extracting appimagetool into $APPIMAGETOOL_DIR"
        rm -rf "$APPIMAGETOOL_DIR"
        mkdir -p "$APPIMAGETOOL_DIR"
        if ! (cd "$APPIMAGETOOL_DIR" && "$APPIMAGETOOL_TOOL" --appimage-extract >/dev/null); then
            echo "ERROR: could not extract appimagetool; delete $CACHE_DIR and retry" >&2
            return 1
        fi
    fi
    if [[ ! -x "$APPIMAGETOOL_RUN" ]]; then
        echo "ERROR: appimagetool AppRun missing at $APPIMAGETOOL_RUN" >&2
        return 1
    fi
    if [[ ! -s "$APPIMAGE_RUNTIME" ]]; then
        echo "==> downloading AppImage type-2 runtime to $APPIMAGE_RUNTIME"
        local tmp="$APPIMAGE_RUNTIME.download.$$"
        if ! curl -fL --retry 3 --retry-delay 2 -o "$tmp" "$APPIMAGE_RUNTIME_URL"; then
            rm -f "$tmp"
            echo "ERROR: could not download the AppImage runtime from $APPIMAGE_RUNTIME_URL" >&2
            return 1
        fi
        chmod 0644 "$tmp"
        mv -f "$tmp" "$APPIMAGE_RUNTIME"
    fi
}

build_appdir() {
    rm -rf "$APPDIR"
    mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/icons/hicolor/scalable/apps"
    install -m 0755 "$BIN" "$APPDIR/usr/bin/deck-host"
    install -m 0644 "$ROOT_DIR/packaging/linux/deck-host.svg" "$APPDIR/deck-host.svg"
    install -m 0644 "$ROOT_DIR/packaging/linux/deck-host.svg" \
        "$APPDIR/usr/share/icons/hicolor/scalable/apps/deck-host.svg"
    cp "$APPDIR/deck-host.svg" "$APPDIR/.DirIcon"

    cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
# Resolve this script's own directory (the AppImage may live under a path with spaces).
HERE="$(dirname -- "$(readlink -f -- "$0")")"
exec "$HERE/usr/bin/deck-host" "$@"
APPRUN
    chmod 0755 "$APPDIR/AppRun"

    cat > "$APPDIR/deck-host.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Version=1.0
Name=Deck Host
GenericName=Phone Companion Host
Comment=Connect the Deck Android app to this PC over the local network
Exec=deck-host
Icon=deck-host
Terminal=false
Categories=Network;
StartupNotify=true
StartupWMClass=deck-host
DESKTOP
    chmod 0644 "$APPDIR/deck-host.desktop"

    if command -v desktop-file-validate >/dev/null 2>&1; then
        desktop-file-validate "$APPDIR/deck-host.desktop"
        echo "==> desktop-file-validate: passed (AppDir deck-host.desktop)"
    fi
}

validate_appimage() {
    local tmp magic rel
    magic="$(head -c 4 "$APPIMAGE_PATH" | od -An -tx1 | tr -d ' \n')"
    if [[ "$magic" != "7f454c46" ]]; then
        echo "ERROR: $APPIMAGE_PATH is not an ELF AppImage" >&2
        return 1
    fi

    tmp="$(mktemp -d "${TMPDIR:-/tmp}/deck-appimage-check.XXXXXX")"
    echo "==> verifying AppImage: extract to $tmp and inspect contents"
    if ! (cd "$tmp" && "$APPIMAGE_PATH" --appimage-extract >/dev/null 2>&1); then
        echo "ERROR: could not extract $APPIMAGE_PATH with --appimage-extract" >&2
        rm -rf "$tmp"
        return 1
    fi
    for rel in AppRun .DirIcon deck-host.desktop deck-host.svg usr/bin/deck-host \
        usr/share/icons/hicolor/scalable/apps/deck-host.svg; do
        if [[ ! -e "$tmp/squashfs-root/$rel" ]]; then
            echo "ERROR: extracted AppImage is missing $rel" >&2
            rm -rf "$tmp"
            return 1
        fi
    done
    if ! cmp -s "$tmp/squashfs-root/usr/bin/deck-host" "$BIN"; then
        echo "ERROR: AppImage payload differs from $BIN" >&2
        rm -rf "$tmp"
        return 1
    fi
    if ! grep -qx 'Exec=deck-host' "$tmp/squashfs-root/deck-host.desktop" \
        || ! grep -qx 'Icon=deck-host' "$tmp/squashfs-root/deck-host.desktop" \
        || ! grep -qx 'Terminal=false' "$tmp/squashfs-root/deck-host.desktop"; then
        echo "ERROR: AppImage deck-host.desktop is missing expected Exec/Icon/Terminal keys" >&2
        rm -rf "$tmp"
        return 1
    fi
    verify_portable_binary "$tmp/squashfs-root/usr/bin/deck-host"

    # AppRun must resolve its own directory even when the AppDir path has spaces.
    mkdir -p "$tmp/path with spaces"
    mv "$tmp/squashfs-root" "$tmp/path with spaces/Deck Host.AppDir"
    if ! "$tmp/path with spaces/Deck Host.AppDir/AppRun" --help 2>/dev/null | grep -q 'Usage: deck-desktop'; then
        echo "ERROR: AppRun failed to launch deck-host from a path containing spaces" >&2
        rm -rf "$tmp"
        return 1
    fi
    rm -rf "$tmp"
    echo "==> AppImage contents and AppRun path handling: passed"
}

build_appimage() {
    if [[ ! -x "$BIN" ]]; then
        echo "ERROR: $BIN is missing; run ./scripts/build-linux-portable.sh first" >&2
        exit 1
    fi
    ensure_appimagetool
    build_appdir

    mkdir -p "$DIST_LINUX" "$APPIMAGE_WORK"
    local tmp_appimage="$DIST_LINUX/.Deck Host-x86_64.tmp.$$.AppImage"
    rm -f "$tmp_appimage"
    echo "==> appimagetool: building $APPIMAGE_NAME"
    if ! (cd "$APPIMAGE_WORK" && ARCH=x86_64 NO_STRIP=1 "$APPIMAGETOOL_RUN" \
        --runtime-file "$APPIMAGE_RUNTIME" "$APPDIR" "$tmp_appimage"); then
        rm -f "$tmp_appimage"
        echo "ERROR: appimagetool failed" >&2
        exit 1
    fi
    if [[ ! -s "$tmp_appimage" ]]; then
        rm -f "$tmp_appimage"
        echo "ERROR: appimagetool produced no output" >&2
        exit 1
    fi
    chmod 0755 "$tmp_appimage"
    mv -f "$tmp_appimage" "$APPIMAGE_PATH"
    (cd "$DIST_LINUX" && sha256sum "$APPIMAGE_NAME" > "$APPIMAGE_NAME.sha256")
    validate_appimage
}

# Launch a GUI binary with a throwaway data dir on a free loopback port, wait
# until it listens, confirm it stays alive, then terminate it. The real data dir
# (~/.local/share/deck) is never touched.
run_launch_smoke() {
    local label="$1"
    shift
    local base_port="${DECK_SMOKE_PORT:-47656}" port="" p i
    local smoke_dir pid logfile start ready=0 elapsed

    for p in $(seq "$base_port" $((base_port + 19))); do
        if ! (exec 3<>"/dev/tcp/127.0.0.1/$p") 2>/dev/null; then
            port="$p"
            break
        fi
    done
    if [[ -z "$port" ]]; then
        echo "ERROR: no free loopback port in $base_port..$((base_port + 19)) for the launch smoke test" >&2
        return 1
    fi

    smoke_dir="$(mktemp -d "${TMPDIR:-/tmp}/deck-portable-smoke.XXXXXX")"
    logfile="$smoke_dir/launch.log"
    echo "==> launch smoke ($label): --dev --data-dir <temp> --bind 127.0.0.1:$port"
    start=$SECONDS
    setsid "$@" --dev --data-dir "$smoke_dir/data" --bind "127.0.0.1:$port" \
        >"$logfile" 2>&1 &
    pid=$!

    for i in $(seq 1 40); do
        if ! kill -0 "$pid" 2>/dev/null; then
            break
        fi
        if (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
            ready=1
            break
        fi
        sleep 0.25
    done

    if [[ "$ready" -ne 1 ]]; then
        echo "ERROR: launch smoke ($label) did not start listening on 127.0.0.1:$port" >&2
        echo "--- launch log ---" >&2
        sed -n '1,40p' "$logfile" >&2 || true
        [[ -f "$smoke_dir/data/deck-desktop.log" ]] && tail -n 20 "$smoke_dir/data/deck-desktop.log" >&2 || true
        kill -KILL -- "-$pid" 2>/dev/null || kill -KILL "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
        rm -rf "$smoke_dir"
        return 1
    fi

    elapsed="$((SECONDS - start))s"
    # Stay alive for a moment after binding to catch immediate crashes/window errors.
    sleep 1.5
    if ! kill -0 "$pid" 2>/dev/null; then
        echo "ERROR: launch smoke ($label) exited right after starting" >&2
        tail -n 20 "$logfile" >&2 || true
        wait "$pid" 2>/dev/null || true
        rm -rf "$smoke_dir"
        return 1
    fi

    kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
    for i in $(seq 1 20); do
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.1
    done
    if kill -0 "$pid" 2>/dev/null; then
        kill -KILL -- "-$pid" 2>/dev/null || kill -KILL "$pid" 2>/dev/null || true
    fi
    wait "$pid" 2>/dev/null || true
    rm -rf "$smoke_dir"
    echo "==> launch smoke ($label): listening on 127.0.0.1:$port after ~$elapsed, stayed alive, stopped cleanly"
}

maybe_run_launch_smoke() {
    if [[ "$RUN_SMOKE" -ne 1 ]]; then
        echo "==> launch smoke skipped (--no-smoke / DECK_SMOKE_LAUNCH=0)"
        return 0
    fi
    if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
        echo "==> launch smoke skipped (no DISPLAY/WAYLAND_DISPLAY)"
        return 0
    fi
    if [[ ! -x "$BIN" ]]; then
        echo "ERROR: launch smoke needs $BIN" >&2
        exit 1
    fi
    run_launch_smoke "portable binary" "$BIN"
    if [[ -x "$APPIMAGE_PATH" && "$NO_APPIMAGE" -eq 0 ]]; then
        run_launch_smoke "AppImage (APPIMAGE_EXTRACT_AND_RUN=1, no FUSE needed)" \
            env APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGE_PATH"
    fi
}

START=$SECONDS
echo "==> Portable Linux Deck Host build (Debian 11 / glibc $MAX_GLIBC ceiling)"

if [[ "$APPIMAGE_ONLY" -eq 0 ]]; then
    build_portable_binary
fi

if [[ "$NO_APPIMAGE" -eq 0 ]]; then
    if [[ "$APPIMAGE_ONLY" -eq 1 ]]; then
        verify_portable_binary "$BIN"
    fi
    build_appimage
elif [[ "$APPIMAGE_ONLY" -eq 0 ]]; then
    echo "==> AppImage skipped (--no-appimage)"
fi

maybe_run_launch_smoke

echo
echo "==> Portable Linux build summary (total $((SECONDS - START))s)"
printf '%-46s %10s bytes  sha256 %s\n' \
    "dist/linux/deck-host" "$(stat -c '%s' "$BIN")" "$(sha256sum "$BIN" | awk '{print $1}')"
if [[ -f "$APPIMAGE_PATH" ]]; then
    printf '%-46s %10s bytes  sha256 %s\n' \
        "dist/linux/$APPIMAGE_NAME" "$(stat -c '%s' "$APPIMAGE_PATH")" "$(sha256sum "$APPIMAGE_PATH" | awk '{print $1}')"
    printf '%-46s %s\n' "dist/linux/$APPIMAGE_NAME.sha256" "written"
fi
