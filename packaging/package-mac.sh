#!/usr/bin/env bash
# Builds dist/StarlitHollow-<version>-mac.zip: a "Starlit Hollow.app" that
# runs on both Apple silicon and Intel Macs. Run on a Mac.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
APP="dist/Starlit Hollow.app"

rustup target add aarch64-apple-darwin x86_64-apple-darwin
for t in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release --target "$t" --target-dir target/installer
done

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
# one program for both kinds of Mac
lipo -create -output "$APP/Contents/MacOS/starlit-hollow" \
  target/installer/aarch64-apple-darwin/release/starlit-hollow \
  target/installer/x86_64-apple-darwin/release/starlit-hollow

# the icon, in every size macOS wants
ICONSET="target/installer/icon.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  sips -z $s $s packaging/icon.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z $d $d packaging/icon.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/icon.icns"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Starlit Hollow</string>
  <key>CFBundleDisplayName</key><string>Starlit Hollow</string>
  <key>CFBundleIdentifier</key><string>io.github.neonwardonmc.starlithollow</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleExecutable</key><string>starlit-hollow</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.role-playing-games</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF

# ad-hoc signature, so Apple silicon Macs will run it
codesign --force --deep --sign - "$APP"

ditto -c -k --keepParent "$APP" "dist/StarlitHollow-$VERSION-mac.zip"
rm -rf "$APP"
echo "Made dist/StarlitHollow-$VERSION-mac.zip"
