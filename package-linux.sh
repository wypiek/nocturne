#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out="${CARGO_TARGET_DIR:-target}/release"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
stage="$work/image"
install -d -m755 "$stage"
arch=$(dpkg --print-architecture)
cargo build --locked --release
desktop-file-validate packaging/Nocturne.desktop
install -Dm755 "$out/nocturne" "$stage/usr/bin/nocturne"
strip --strip-unneeded "$stage/usr/bin/nocturne"
install -Dm644 packaging/Nocturne.desktop "$stage/usr/share/applications/Nocturne.desktop"
convert assets/icon.png -resize 512x512 "$work/Nocturne.png"
install -Dm644 "$work/Nocturne.png" "$stage/usr/share/icons/hicolor/512x512/apps/Nocturne.png"
install -d "$stage/usr/share/doc/nocturne"
install -m644 assets/*-OFL.txt "$stage/usr/share/doc/nocturne/"

glibc=$(objdump -T "$stage/usr/bin/nocturne" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)
size=$(du -sk "$stage/usr" | cut -f1)
mkdir -m755 "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: nocturne
Version: $version-1
Architecture: $arch
Section: sound
Priority: optional
Installed-Size: $size
Maintainer: wypiek <187956479+wypiek@users.noreply.github.com>
Homepage: https://github.com/wypiek/nocturne
Depends: libc6 (>= ${glibc#GLIBC_}), libgcc-s1, libasound2t64 | libasound2, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libvulkan1, libwayland-client0, libfontconfig1
Description: Local music player with animated ASCII visualizers
 Play audio files with album artwork, a queue and Discord Rich Presence.
CONTROL
dpkg-deb --root-owner-group -Zxz -z6 --build "$stage" "$out/nocturne_${version}-1_${arch}.deb"
if command -v rpmbuild >/dev/null; then
    rpmbuild -bb --define "_dbpath $work/rpmdb" --define "_topdir $work/build" \
        --define "staged $stage" --define "app_version $version" packaging/nocturne.spec
    cp "$work"/build/RPMS/*/nocturne-*.rpm "$out/"
fi
