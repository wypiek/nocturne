#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --locked
out="${CARGO_TARGET_DIR:-target}/release"
app="$out/Nocturne.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$out/nocturne" "$app/Contents/MacOS/nocturne"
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
codesign --force --sign - "$app"
echo "Built $app"
