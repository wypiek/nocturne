#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
target="${CARGO_TARGET_DIR:-target}"
out="$target/release"
mkdir -p "$out"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [[ ${1:-} == --universal ]]; then
    for arch in aarch64 x86_64; do
        cargo build --release --locked --features gpui/runtime_shaders --target "$arch-apple-darwin"
    done
    lipo -create "$target"/{aarch64,x86_64}-apple-darwin/release/nocturne -output "$out/nocturne-universal"
    lipo -verify_arch arm64 x86_64 "$out/nocturne-universal"
    executable="$out/nocturne-universal"
    platform=universal
else
    cargo build --release --locked --features gpui/runtime_shaders
    executable="$out/nocturne"
    platform=$(uname -m)
fi
app="$out/Nocturne.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$executable" "$app/Contents/MacOS/nocturne"
cp assets/*-OFL.txt "$app/Contents/Resources/"
cat >"$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Nocturne</string>
  <key>CFBundleIdentifier</key><string>local.nocturne.player</string>
  <key>CFBundleExecutable</key><string>nocturne</string>
  <key>CFBundleIconFile</key><string>Nocturne.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMusicFolderUsageDescription</key><string>Read the audio tracks you choose for your local library.</string>
</dict>
</plist>
PLIST
icons="$out/Nocturne.iconset"
mkdir -p "$icons"
for n in 16 32 128 256 512; do
    sips -z "$n" "$n" assets/icon.png --out "$icons/icon_${n}x${n}.png" >/dev/null
    sips -z "$((2*n))" "$((2*n))" assets/icon.png --out "$icons/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/Nocturne.icns"
plutil -replace CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
echo "Built $app"
codesign --verify --strict --verbose "$app"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
ditto "$app" "$stage/Nocturne.app"
ln -s /Applications "$stage/Applications"
dmg="$out/Nocturne-$version-macOS-$platform.dmg"
hdiutil create -ov -format UDZO -volname Nocturne -srcfolder "$stage" "$dmg"
hdiutil verify "$dmg"
echo "Built $dmg"
