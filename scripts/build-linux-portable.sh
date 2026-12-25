#!/usr/bin/env bash
# Build the portable x86_64 Linux DrawerDeck artifacts. The version is read from
# crates/desktop/Cargo.toml.
#
#   dist/linux/drawerdeck                                 portable GUI binary (stripped), built in Debian 11 (glibc 2.31)
#   dist/linux/DrawerDeck-x86_64.AppImage                  one-file AppImage; AppRun checks the desktop libraries first
#   dist/linux/DrawerDeck-x86_64.AppImage.sha256
#   dist/linux/drawerdeck_<version>_amd64.deb             Debian/Ubuntu/Mint package, built in the same Debian 11 image
#   dist/linux/drawerdeck-<version>-linux-x86_64.tar.gz   no-root tarball: install.sh and uninstall.sh
#
# The binary is compiled inside Docker using packaging/linux/Dockerfile.build so
# it links only GLIBC symbols <= 2.31 (Ubuntu 20.04+, Debian 11+, RHEL/Rocky/Alma 9+,
# Mint 21+, Fedora, Arch/Manjaro, openSUSE Leap 15.5+ x86_64 with X11/Wayland+OpenGL).
# Docker caches live in the named volumes deck-portable-registry and
# deck-portable-target (not in the repo). appimagetool is downloaded and
# extracted under ${XDG_CACHE_HOME:-$HOME/.cache}/deck-build/, never in the repo.
# Packaging inputs are in packaging/linux and packaging/brand (the icon ladder); the staged payload
# is written to target/linux-package/ (gitignored).
#
# Usage: ./scripts/build-linux-portable.sh [--no-appimage] [--appimage-only]
#                                         [--rebuild-image] [--no-smoke]
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT_DIR"

DIST_LINUX="$ROOT_DIR/dist/linux"
BIN="$DIST_LINUX/drawerdeck"

IMAGE_NAME="${DECK_DOCKER_IMAGE:-deck-linux-portable-builder}"
DOCKERFILE="$ROOT_DIR/packaging/linux/Dockerfile.build"
BUILD_CTX="$ROOT_DIR/packaging/linux"
REGISTRY_VOLUME="${DECK_CARGO_REGISTRY_VOLUME:-deck-portable-registry}"
TARGET_VOLUME="${DECK_CARGO_TARGET_VOLUME:-deck-portable-target}"
MAX_GLIBC="2.31"

# Single source of the version: the desktop crate's package version.
DECK_VERSION="$(sed -n 's/^version = "\([^"]*\)"$/\1/p' "$ROOT_DIR/crates/desktop/Cargo.toml" | head -n 1)"
if [[ -z "$DECK_VERSION" ]]; then
    echo "ERROR: could not read the version from crates/desktop/Cargo.toml" >&2
    exit 1
fi
DEB_NAME="drawerdeck_${DECK_VERSION}_amd64.deb"
TARBALL_NAME="drawerdeck-${DECK_VERSION}-linux-x86_64.tar.gz"
DEB_PATH="$DIST_LINUX/$DEB_NAME"
TARBALL_PATH="$DIST_LINUX/$TARBALL_NAME"
PACKAGE_WORK="$ROOT_DIR/target/linux-package"
PAYLOAD_DIR="$PACKAGE_WORK/payload"
DESKTOP_TEMPLATE="$ROOT_DIR/packaging/linux/deck-host.desktop"
ICON_SIZES="16 32 48 64 128 256 512"
BRAND_DIR="$ROOT_DIR/packaging/brand"

APPIMAGE_NAME="DrawerDeck-x86_64.AppImage"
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
APPDIR="$APPIMAGE_WORK/DrawerDeck.AppDir"

NO_APPIMAGE=0
APPIMAGE_ONLY=0
REBUILD_IMAGE=0
RUN_SMOKE="${DECK_SMOKE_LAUNCH:-1}"

usage() {
    cat <<EOF
Usage: ./scripts/build-linux-portable.sh [options]

Builds the portable Linux x86_64 desktop binary in a Debian 11 (glibc 2.31)
Docker container, then packages it as an AppImage, a .deb and a tarball installer.

Options:
  --no-appimage     Skip the AppImage (the .deb and tarball are still built)
  --appimage-only   Rebuild only the AppImage from the existing dist/linux/drawerdeck
  --rebuild-image   Rebuild the Docker image without cache
  --no-smoke        Skip the GUI launch smoke test (also DECK_SMOKE_LAUNCH=0)
  -h, --help        Show this help

Outputs (gitignored):
  dist/linux/drawerdeck
  dist/linux/$APPIMAGE_NAME
  dist/linux/$APPIMAGE_NAME.sha256
  dist/linux/$DEB_NAME
  dist/linux/$TARBALL_NAME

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
    mkdir -p "$APPDIR/usr/bin"
    install -m 0755 "$BIN" "$APPDIR/usr/bin/drawerdeck"
    install -m 0755 "$ROOT_DIR/packaging/linux/AppRun" "$APPDIR/AppRun"
    # The 256 px mark is the AppDir icon and .DirIcon; the hicolor tree gets the full ladder.
    install -m 0644 "$BRAND_DIR/open-deck-256.png" "$APPDIR/deck-host.png"
    cp "$APPDIR/deck-host.png" "$APPDIR/.DirIcon"
    install -m 0644 "$DESKTOP_TEMPLATE" "$APPDIR/deck-host.desktop"
    local licence
    for licence in LICENSE-MIT LICENSE-APACHE THIRD_PARTY_LICENSES.md; do
        install -m 0644 "$ROOT_DIR/$licence" "$APPDIR/$licence"
    done

    if command -v desktop-file-validate >/dev/null 2>&1; then
        desktop-file-validate "$APPDIR/deck-host.desktop"
        echo "==> desktop-file-validate: passed (AppDir deck-host.desktop)"
    fi
}

# Stage the files shared by the .deb and the tarball under target/linux-package/payload.
# The layout mirrors the installed paths: usr/bin, usr/share, usr/lib.
build_payload() {
    rm -rf "$PACKAGE_WORK"
    mkdir -p "$PAYLOAD_DIR/usr/bin" \
        "$PAYLOAD_DIR/usr/share/applications" \
        "$PAYLOAD_DIR/usr/lib/udev/rules.d" \
        "$PAYLOAD_DIR/usr/lib/modules-load.d"
    install -m 0755 "$BIN" "$PAYLOAD_DIR/usr/bin/drawerdeck"
    install -m 0644 "$DESKTOP_TEMPLATE" "$PAYLOAD_DIR/usr/share/applications/deck-host.desktop"
    mkdir -p "$PAYLOAD_DIR/usr/share/doc/drawerdeck"
    local licence
    for licence in LICENSE-MIT LICENSE-APACHE THIRD_PARTY_LICENSES.md; do
        install -m 0644 "$ROOT_DIR/$licence" "$PAYLOAD_DIR/usr/share/doc/drawerdeck/$licence"
    done
    local size
    for size in $ICON_SIZES; do
        mkdir -p "$PAYLOAD_DIR/usr/share/icons/hicolor/${size}x${size}/apps"
        install -m 0644 "$BRAND_DIR/open-deck-$size.png" \
            "$PAYLOAD_DIR/usr/share/icons/hicolor/${size}x${size}/apps/deck-host.png"
    done
    install -m 0644 "$ROOT_DIR/packaging/linux/70-deck-uinput.rules" \
        "$PAYLOAD_DIR/usr/lib/udev/rules.d/70-deck-uinput.rules"
    install -m 0644 "$ROOT_DIR/packaging/linux/deck-uinput.conf" \
        "$PAYLOAD_DIR/usr/lib/modules-load.d/deck-uinput.conf"
    if command -v desktop-file-validate >/dev/null 2>&1; then
        desktop-file-validate "$PAYLOAD_DIR/usr/share/applications/deck-host.desktop"
        echo "==> desktop-file-validate: passed (payload deck-host.desktop)"
    fi
}

# Build the .deb inside the Debian 11 image, where dpkg-deb runs from the staged payload.
build_deb() {
    echo "==> docker run: dpkg-deb $DEB_NAME (Debian 11 image)"
    docker run --rm \
        -e HOST_UID="$(id -u)" \
        -e HOST_GID="$(id -g)" \
        -e DECK_VERSION="$DECK_VERSION" \
        -e DECK_PAYLOAD="/work/target/linux-package/payload" \
        -e DECK_DEB_OUT="/out/linux/$DEB_NAME" \
        -v "$ROOT_DIR:/work" \
        -v "$DIST_LINUX:/out/linux" \
        "$IMAGE_NAME" \
        sh /work/packaging/linux/build-deb.sh
    if [[ ! -s "$DEB_PATH" ]]; then
        echo "ERROR: $DEB_PATH was not produced" >&2
        exit 1
    fi
}

# Check the finished .deb from the host: unpack data.tar.xz and confirm the payload and desktop entry.
validate_deb() {
    local tmp
    if ! command -v ar >/dev/null 2>&1; then
        echo "ERROR: ar (binutils) is required to inspect $DEB_PATH" >&2
        return 1
    fi
    tmp="$(mktemp -d "${TMPDIR:-/tmp}/deck-deb-check.XXXXXX")"
    if ! ar p "$DEB_PATH" data.tar.xz | tar -xJf - -C "$tmp"; then
        echo "ERROR: could not unpack data.tar.xz from $DEB_PATH" >&2
        rm -rf "$tmp"
        return 1
    fi
    local rel
    for rel in usr/bin/drawerdeck usr/share/applications/deck-host.desktop \
        usr/share/icons/hicolor/256x256/apps/deck-host.png \
        usr/share/icons/hicolor/512x512/apps/deck-host.png \
        usr/lib/udev/rules.d/70-deck-uinput.rules usr/lib/modules-load.d/deck-uinput.conf; do
        if [[ ! -e "$tmp/$rel" ]]; then
            echo "ERROR: $DEB_NAME is missing $rel" >&2
            rm -rf "$tmp"
            return 1
        fi
    done
    if ! cmp -s "$tmp/usr/bin/drawerdeck" "$BIN"; then
        echo "ERROR: $DEB_NAME payload differs from $BIN" >&2
        rm -rf "$tmp"
        return 1
    fi
    if [[ "$(readlink "$tmp/usr/bin/deck-host" 2>/dev/null || true)" != "drawerdeck" ]]; then
        echo "ERROR: $DEB_NAME does not link usr/bin/deck-host to drawerdeck (autostart entries from 0.1.x name that path)" >&2
        rm -rf "$tmp"
        return 1
    fi
    if command -v desktop-file-validate >/dev/null 2>&1; then
        desktop-file-validate "$tmp/usr/share/applications/deck-host.desktop"
        echo "==> desktop-file-validate: passed (extracted $DEB_NAME deck-host.desktop)"
    fi
    rm -rf "$tmp"
    echo "==> $DEB_NAME: payload and desktop entry check passed"
}

# Plain tarball: the same payload plus install.sh and uninstall.sh, rooted in one folder.
build_tarball() {
    local top="drawerdeck-${DECK_VERSION}-linux-x86_64" stage tmp
    stage="$PACKAGE_WORK/tarball"
    mkdir -p "$stage/$top"
    cp -R "$PAYLOAD_DIR/usr" "$stage/$top/usr"
    install -m 0755 "$ROOT_DIR/packaging/linux/install.sh" "$stage/$top/install.sh"
    install -m 0755 "$ROOT_DIR/packaging/linux/uninstall.sh" "$stage/$top/uninstall.sh"
    local licence
    for licence in LICENSE-MIT LICENSE-APACHE THIRD_PARTY_LICENSES.md; do
        install -m 0644 "$ROOT_DIR/$licence" "$stage/$top/$licence"
    done
    tmp="$DIST_LINUX/.$TARBALL_NAME.tmp.$$"
    tar -C "$stage" --owner=0 --group=0 --numeric-owner -czf "$tmp" "$top"
    chmod 0644 "$tmp"
    mv -f "$tmp" "$TARBALL_PATH"
    echo "==> built $TARBALL_NAME"
    local listing
    listing="$(tar -tzf "$TARBALL_PATH")"
    if ! grep -qx "$top/install.sh" <<<"$listing" \
        || ! grep -qx "$top/usr/bin/drawerdeck" <<<"$listing"; then
        echo "ERROR: $TARBALL_NAME does not contain install.sh and usr/bin/drawerdeck" >&2
        return 1
    fi
}

build_linux_packages() {
    build_payload
    build_deb
    validate_deb
    build_tarball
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
    for rel in AppRun .DirIcon deck-host.desktop deck-host.png usr/bin/drawerdeck; do
        if [[ ! -e "$tmp/squashfs-root/$rel" ]]; then
            echo "ERROR: extracted AppImage is missing $rel" >&2
            rm -rf "$tmp"
            return 1
        fi
    done
    if ! cmp -s "$tmp/squashfs-root/usr/bin/drawerdeck" "$BIN"; then
        echo "ERROR: AppImage payload differs from $BIN" >&2
        rm -rf "$tmp"
        return 1
    fi
    if ! cmp -s "$tmp/squashfs-root/AppRun" "$ROOT_DIR/packaging/linux/AppRun"; then
        echo "ERROR: AppImage AppRun differs from packaging/linux/AppRun" >&2
        rm -rf "$tmp"
        return 1
    fi
    if ! cmp -s "$tmp/squashfs-root/.DirIcon" "$tmp/squashfs-root/deck-host.png"; then
        echo "ERROR: AppImage .DirIcon is not the deck-host.png icon" >&2
        rm -rf "$tmp"
        return 1
    fi
    if ! grep -qx 'Exec=drawerdeck' "$tmp/squashfs-root/deck-host.desktop" \
        || ! grep -qx 'Icon=deck-host' "$tmp/squashfs-root/deck-host.desktop" \
        || ! grep -qx 'Terminal=false' "$tmp/squashfs-root/deck-host.desktop"; then
        echo "ERROR: AppImage deck-host.desktop is missing expected Exec/Icon/Terminal keys" >&2
        rm -rf "$tmp"
        return 1
    fi
    verify_portable_binary "$tmp/squashfs-root/usr/bin/drawerdeck"

    # AppRun must resolve its own directory even when the AppDir path has spaces.
    mkdir -p "$tmp/path with spaces"
    mv "$tmp/squashfs-root" "$tmp/path with spaces/DrawerDeck.AppDir"
    if ! "$tmp/path with spaces/DrawerDeck.AppDir/AppRun" --help 2>/dev/null | grep -q 'Usage: drawerdeck'; then
        echo "ERROR: AppRun failed to launch drawerdeck from a path containing spaces" >&2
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
    local tmp_appimage="$DIST_LINUX/.$APPIMAGE_NAME.tmp.$$"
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
    (cd "$DIST_LINUX" && sha256sum -c "$APPIMAGE_NAME.sha256")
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
echo "==> Portable Linux DrawerDeck build (version $DECK_VERSION, Debian 11 / glibc $MAX_GLIBC ceiling)"

if [[ "$APPIMAGE_ONLY" -eq 0 ]]; then
    build_portable_binary
    build_linux_packages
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

summary_line() {
    printf '%-58s %10s bytes  sha256 %s\n' \
        "${1#"$ROOT_DIR/"}" "$(stat -c '%s' "$1")" "$(sha256sum "$1" | awk '{print $1}')"
}

echo
echo "==> Portable Linux build summary (total $((SECONDS - START))s)"
summary_line "$BIN"
if [[ "$APPIMAGE_ONLY" -eq 0 && -f "$DEB_PATH" ]]; then
    summary_line "$DEB_PATH"
    summary_line "$TARBALL_PATH"
fi
if [[ "$NO_APPIMAGE" -eq 0 && -f "$APPIMAGE_PATH" ]]; then
    summary_line "$APPIMAGE_PATH"
    printf '%-58s %s\n' "${APPIMAGE_SHA#"$ROOT_DIR/"}" "written, verified with sha256sum -c"
fi
