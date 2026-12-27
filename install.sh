#!/bin/sh
# Installs the newest Atmos for this user, or updates it:
#   curl -fsSL https://raw.githubusercontent.com/csfh/atmos/rune/install.sh | sh
# `atmos update` runs this same script, with the version it has in ATMOS_HAVE and the name of its
# command in ATMOS_NAME. Only the release that GitHub has as the latest counts, so no pre-release. To try
# one of those, set ATMOS_RELEASES to https://api.github.com/repos/csfh/atmos/releases/tags/v1.2.3
set -eu

fail() {
    echo "atmos: $*" >&2
    exit 1
}

main() {
    releases=${ATMOS_RELEASES:-https://api.github.com/repos/csfh/atmos/releases/latest}
    [ "$(uname -s)" = Linux ] || fail "Atmos is for Omarchy, which is Linux"
    case $(uname -m) in
    x86_64) arch=x86_64 ;;
    aarch64 | arm64) arch=aarch64 ;;
    *) fail "there is no build for $(uname -m)" ;;
    esac
    for program in curl tar sha256sum; do
        command -v "$program" >/dev/null || fail "$program is needed"
    done

    # Releases of the original Atmos have no such file.
    listed=$(curl -fsSL "$releases") || fail "GitHub could not be asked for the latest release"
    archive=$(printf '%s' "$listed" | grep -o "\"browser_download_url\": *\"[^\"]*-linux-$arch\.tar\.gz\"" | head -n 1 | cut -d '"' -f 4)
    [ -n "$archive" ] || fail "the latest release has no build for $arch"
    file=${archive##*/}
    version=${file#atmos-}
    version=${version%"-linux-$arch.tar.gz"}
    if [ "$version" = "${ATMOS_HAVE:-}" ]; then
        echo "Atmos $version is the newest."
        return
    fi
    # Whoever tries a pre-release is not taken back. 1.2.3-rc.1 comes before 1.2.3, which sort knows of a ~ but not of a -.
    if [ "$(printf '%s\n' "$version" "${ATMOS_HAVE:-0}" | tr - '~' | sort -V | tail -n 1)" != "$(echo "$version" | tr - '~')" ]; then
        echo "Atmos $ATMOS_HAVE is newer than the latest release, $version."
        return
    fi

    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    echo "Downloading Atmos $version"
    curl -fsSL -o "$work/$file" "$archive" || fail "$file could not be downloaded"
    curl -fsSL -o "$work/SHA256SUMS" "${archive%/*}/SHA256SUMS" || fail "the checksums could not be downloaded"
    (cd "$work" && grep -F "  $file" SHA256SUMS | sha256sum -c --status) || fail "$file is damaged, so nothing was installed"
    mkdir "$work/atmos"
    tar -xzf "$work/$file" -C "$work/atmos" --no-same-owner
    "$work/atmos/atmos" install --as "${ATMOS_NAME:-atmos}"
}

# The whole script has arrived when this line is read.
main
