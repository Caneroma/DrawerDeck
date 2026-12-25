#!/usr/bin/env bash
# The file list of one release. This is the one place the release scripts and
# the release workflow read the names from.
#
# Sourced, not run: scripts/sign-release.sh, scripts/release-dry-run.sh and
# .github/workflows/release.yml call `release_files VERSION`, which prints one
# line per file: "NAME" for a file the build makes, or "NAME SOURCE" for a copy
# of the file SOURCE.
#
# Why the copies: an update from 0.1.x looks for the old file names (DeckHost-...,
# deck-host-...) and finds the file it wants only under those names. Each copy is
# the same file byte for byte, and every copy is listed in the signed SHA256SUMS.
# The new app looks for the new names only (crates/host/src/update/).
release_files() {
    local version="$1"
    cat <<LIST
DrawerDeck-x86_64.AppImage
DrawerDeck-Setup.exe
DrawerDeck.exe
drawerdeck_${version}_amd64.deb
drawerdeck-${version}-linux-x86_64.tar.gz
DeckHost-x86_64.AppImage DrawerDeck-x86_64.AppImage
DeckHost-Setup.exe DrawerDeck-Setup.exe
deck-host-${version}-linux-x86_64.tar.gz drawerdeck-${version}-linux-x86_64.tar.gz
LIST
}
