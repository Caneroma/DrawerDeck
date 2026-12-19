# Package names per distro family (POSIX sh). Sourced by the in-container runners.
# DECK_MATRIX_FAMILY is one of apt (Ubuntu, Debian), dnf (Fedora), zypper (openSUSE
# Leap) or pacman (Arch). The runtime list is what a desktop already has; the
# display list is the virtual display and check tooling used only by these checks.

# Debian 11 is past regular security support. Its security suite is served from the
# archive, and the mirror's index lists package versions its pool no longer has.
apt_fix_eol_sources() {
    if grep -q '^VERSION_CODENAME=bullseye$' /etc/os-release 2>/dev/null; then
        sed -i 's#http://deb.debian.org/debian-security#http://archive.debian.org/debian-security#g' /etc/apt/sources.list
        printf 'Acquire::Check-Valid-Until "false";\n' >/etc/apt/apt.conf.d/99deck-matrix
    fi
}

pkg_update() {
    case "$DECK_MATRIX_FAMILY" in
        apt) apt_fix_eol_sources && apt-get update ;;
        dnf) dnf -y makecache ;;
        zypper) zypper -n --gpg-auto-import-keys refresh ;;
        pacman) pacman-key --init && pacman-key --populate archlinux && pacman -Sy --noconfirm ;;
        *) echo "unknown package family: $DECK_MATRIX_FAMILY" >&2; return 1 ;;
    esac
}

pkg_install() {
    case "$DECK_MATRIX_FAMILY" in
        apt) apt-get install -y --no-install-recommends "$@" ;;
        dnf) dnf -y install --setopt=install_weak_deps=False "$@" ;;
        zypper) zypper -n install --no-recommends "$@" ;;
        pacman) pacman -S --noconfirm --needed "$@" ;;
    esac
}

# pkg_install_file PATH: installs a local .deb with apt so its Depends line is resolved.
pkg_install_file() {
    apt-get install -y --no-install-recommends "$1"
}

# *_retry: one more attempt after a fresh index, for transient mirror errors.
pkg_install_retry() {
    pkg_install "$@" && return 0
    pkg_update && pkg_install "$@"
}

pkg_install_file_retry() {
    pkg_install_file "$1" && return 0
    pkg_update && pkg_install_file "$1"
}

pkgs_runtime() {
    case "$DECK_MATRIX_FAMILY" in
        apt) echo "libxkbcommon0 libxkbcommon-x11-0 libgl1 libegl1 libwayland-client0 libx11-6 libx11-xcb1 libxcursor1 libxi6" ;;
        dnf) echo "libxkbcommon libxkbcommon-x11 mesa-libGL mesa-libEGL libwayland-client libX11 libX11-xcb libXcursor libXi" ;;
        zypper) echo "libxkbcommon0 libxkbcommon-x11-0 Mesa-libGL1 Mesa-libEGL1 libwayland-client0 libX11-6 libX11-xcb1 libXcursor1 libXi6" ;;
        pacman) echo "libxkbcommon libxkbcommon-x11 mesa libglvnd wayland libx11 libxcursor libxi" ;;
    esac
}

pkgs_display() {
    case "$DECK_MATRIX_FAMILY" in
        apt) echo "xvfb x11-utils imagemagick libgl1-mesa-dri ca-certificates tar gzip util-linux passwd" ;;
        dnf) echo "xorg-x11-server-Xvfb xwininfo ImageMagick mesa-dri-drivers ca-certificates tar gzip util-linux shadow-utils" ;;
        zypper) echo "xorg-x11-server xwininfo ImageMagick Mesa-dri ca-certificates tar gzip util-linux shadow" ;;
        pacman) echo "xorg-server-xvfb xorg-xwininfo imagemagick mesa ca-certificates tar gzip util-linux" ;;
    esac
}

pkgs_weston() {
    echo "weston"
}

# Wine packages for scripts/verify-windows-wine.sh. Debian 12 ships Wine 8 (no
# bcryptprimitives.dll); Arch ships current Wine, used by default for the Windows check.
pkgs_wine() {
    case "$DECK_MATRIX_FAMILY" in
        apt) echo "wine64 xvfb x11-utils imagemagick libgl1-mesa-dri ca-certificates tar gzip util-linux passwd" ;;
        pacman) echo "wine xorg-server-xvfb xorg-xwininfo imagemagick mesa ca-certificates tar gzip util-linux shadow" ;;
        *) echo "unknown package family: $DECK_MATRIX_FAMILY" >&2; return 1 ;;
    esac
}
