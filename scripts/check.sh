#!/usr/bin/env bash
set -euo pipefail

# Resolve repository root from this script's location so it can be run from anywhere.
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT_DIR"

export PATH="$HOME/.cargo/bin:$PATH"

echo "==> Deck check: repo $ROOT_DIR"

echo "==> cargo fmt --all -- --check"
cargo fmt --all -- --check

echo "==> cargo clippy --workspace --all-targets -- -D warnings"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> cargo test --workspace"
cargo test --workspace

echo "==> Windows target checks (deck-host and deck-desktop)"
if command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
    cargo check -p deck-host --target x86_64-pc-windows-gnu
    cargo check -p deck-desktop --target x86_64-pc-windows-gnu
    WINDOWS_CHECK="passed (deck-host, deck-desktop)"
else
    echo "SKIPPED: Windows target checks (needs x86_64-w64-mingw32-gcc; not installed; no toolchains changed)"
    WINDOWS_CHECK="skipped (x86_64-w64-mingw32-gcc not installed)"
fi

echo "==> Web client tests (node --test)"
if command -v node >/dev/null 2>&1; then
    node --test 'web/test/**/*.test.js'
    WEB_TESTS="passed"
else
    echo "SKIPPED: web client tests (node not installed)"
    WEB_TESTS="skipped (node not installed)"
fi

echo "==> Android JVM tests and debug APK"
if [[ -z "${ANDROID_HOME:-}" && -d "$HOME/Android/Sdk" ]]; then
    export ANDROID_HOME="$HOME/Android/Sdk"
fi
(
    cd "$ROOT_DIR/android"
    ./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon
)

APK="$ROOT_DIR/android/app/build/outputs/apk/debug/app-debug.apk"
if [[ ! -f "$APK" ]]; then
    echo "ERROR: expected debug APK not found at $APK" >&2
    exit 1
fi
APK_SIZE_BYTES="$(stat -c '%s' "$APK")"
APK_SHA256="$(sha256sum "$APK" | awk '{print $1}')"

echo
echo "==> Deck check summary"
echo "Rust fmt/clippy: passed"
echo "Rust workspace tests: passed"
echo "Windows target checks (host + desktop): $WINDOWS_CHECK"
echo "Web client tests (node --test): $WEB_TESTS"
echo "Android JVM tests (:app:testDebugUnitTest): passed"
echo "Android debug APK (:app:assembleDebug): built"
echo "APK path: $APK"
echo "APK size: $APK_SIZE_BYTES bytes"
echo "APK sha256: $APK_SHA256"
