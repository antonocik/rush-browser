#!/usr/bin/env bash
# Wraps the built binary in a Rush.app bundle: macOS only treats a bundle as a real
# application (Dock icon, menu bar, proper activation).
set -euo pipefail

target="${1:?target}"
app="${2:?path ke Rush.app}"
icon="${3:-}"

bin="target/$target/release/rush-browser"
if [ ! -x "$bin" ]; then
  echo "biner tidak ditemukan: $bin" >&2
  exit 1
fi

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/rush-browser"

icon_plist=""
if [ -n "$icon" ] && [ -f "$icon" ]; then
  cp "$icon" "$app/Contents/Resources/Rush.icns"
  icon_plist="<key>CFBundleIconFile</key><string>Rush</string>"
fi

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Rush</string>
  <key>CFBundleDisplayName</key><string>Rush Browser</string>
  <key>CFBundleIdentifier</key><string>id.rush.browser</string>
  <key>CFBundleExecutable</key><string>rush-browser</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  ${icon_plist}
</dict>
</plist>
PLIST

# Ad-hoc signature keeps Gatekeeper quiet about an unsigned, downloaded bundle.
codesign --force --deep --sign - "$app" > /dev/null 2>&1 || true

echo "tulis $app"
