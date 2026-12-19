#!/usr/bin/env bash
# Run the Linux media backend against a fake MPRIS player inside Docker.
#
#   1. Build the mpris_probe example in the Debian 11 builder image, so the
#      binary links glibc 2.31 and also runs on Debian 12.
#   2. Start a Debian 12 container with its own private session bus
#      (dbus-run-session), the fake player from mpris-fake-player.py, and the
#      probe. The probe prints a snapshot, sends Next and PlayPause, and prints
#      the snapshot again.
#
# The containers get no --privileged, no /run/user, no host session bus socket,
# no audio devices and no host audio tools. The repository is mounted read-only.
# Nothing here reads or writes the desktop session. Output goes to stdout only.
#
# Usage: packaging/verify/run-mpris-check.sh
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/../.." && pwd)"

BUILDER_IMAGE="${DECK_DOCKER_IMAGE:-deck-linux-portable-builder}"
REGISTRY_VOLUME="${DECK_CARGO_REGISTRY_VOLUME:-deck-portable-registry}"
TARGET_VOLUME="${DECK_CARGO_TARGET_VOLUME:-deck-portable-target}"
RUNTIME_IMAGE="${DECK_MPRIS_RUNTIME_IMAGE:-debian:12}"
WORK_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/deck-build/mpris-check"

if ! command -v docker >/dev/null 2>&1; then
    echo "ERROR: docker is required for this check" >&2
    exit 1
fi

mkdir -p "$WORK_DIR"
rm -f "$WORK_DIR/mpris_probe" "$WORK_DIR/inside.sh"

echo "==> building mpris_probe in $BUILDER_IMAGE (Debian 11, glibc 2.31)"
docker run --rm \
    -e HOST_UID="$(id -u)" \
    -e HOST_GID="$(id -g)" \
    -v "$ROOT_DIR:/work:ro" \
    -v "$REGISTRY_VOLUME:/usr/local/cargo/registry" \
    -v "$TARGET_VOLUME:/target" \
    -v "$WORK_DIR:/out" \
    --workdir /work \
    "$BUILDER_IMAGE" \
    bash -euo pipefail -c '
        cargo build --locked -p deck-host --example mpris_probe
        install -m 0755 /target/debug/examples/mpris_probe /out/mpris_probe
        chown "${HOST_UID:-0}:${HOST_GID:-0}" /out/mpris_probe
        echo "==> built /out/mpris_probe"
    '

cat > "$WORK_DIR/inside.sh" <<'INSIDE'
#!/bin/sh
# Runs under dbus-run-session: the bus address is private to this container.
set -eu
rm -f /tmp/fake-ready /tmp/fake-player.log
python3 /verify/mpris-fake-player.py --ready-file /tmp/fake-ready >/tmp/fake-player.log 2>&1 &
fake=$!
i=0
while [ ! -f /tmp/fake-ready ] && [ "$i" -lt 100 ]; do
    sleep 0.1
    i=$((i + 1))
done
echo "==> fake player ready: $([ -f /tmp/fake-ready ] && echo yes || echo no)"
echo "==> DBUS_SESSION_BUS_ADDRESS is set for the probe: ${DBUS_SESSION_BUS_ADDRESS:+yes}"
status=0
/check/mpris_probe || status=$?
echo "==> fake player log"
cat /tmp/fake-player.log
kill "$fake" 2>/dev/null || true
exit "$status"
INSIDE
chmod 0755 "$WORK_DIR/inside.sh"

echo "==> running the probe in $RUNTIME_IMAGE on a private session bus"
docker run --rm \
    -v "$WORK_DIR:/check:ro" \
    -v "$SCRIPT_DIR:/verify:ro" \
    "$RUNTIME_IMAGE" \
    sh -euc '
        export DEBIAN_FRONTEND=noninteractive
        apt-get update -qq >/dev/null
        apt-get install -y -qq --no-install-recommends \
            dbus-daemon dbus-bin python3-dbus-next >/dev/null
        exec dbus-run-session -- sh /check/inside.sh
    '
