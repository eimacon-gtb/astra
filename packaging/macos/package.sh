#!/bin/bash
# Build Astra.app (Apple silicon + Intel) and Astra-macOS.dmg into dist/.
#
#   packaging/macos/package.sh
#
# With no settings the app is signed ad hoc: it runs, but macOS asks people to
# approve it on first launch. To ship without that warning, set:
#   SIGN_IDENTITY   "Developer ID Application: Name (TEAMID)"
#   APPLE_ID, APPLE_TEAM_ID, APPLE_APP_PASSWORD   to notarize as well
set -euo pipefail
cd "$(dirname "$0")/../.."

export MACOSX_DEPLOYMENT_TARGET=11.0
identity="${SIGN_IDENTITY:--}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
app=dist/Astra.app
dmg=dist/Astra-macOS.dmg
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

for target in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release --locked --bin Astra --target "$target"
done

rm -rf "$app" "$dmg"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/Astra" \
  target/aarch64-apple-darwin/release/Astra target/x86_64-apple-darwin/release/Astra
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"

iconset="$work/Astra.iconset"
mkdir "$iconset"
for size in 16 32 128 256 512; do
  sips -z $size $size assets/astra-mac-1024.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) assets/astra-mac-1024.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Astra.icns"

sign=(codesign --force --options runtime --sign "$identity")
[ "$identity" = "-" ] || sign+=(--timestamp)
"${sign[@]}" "$app"
codesign --verify --strict "$app"

mkdir "$work/dmg"
cp -R "$app" "$work/dmg/"
ln -s /Applications "$work/dmg/Applications"
hdiutil create -volname Astra -srcfolder "$work/dmg" -format UDZO -ov "$dmg" >/dev/null

if [ "$identity" != "-" ]; then
  codesign --force --timestamp --sign "$identity" "$dmg"
  if [ -n "${APPLE_ID:-}" ]; then
    xcrun notarytool submit "$dmg" --wait \
      --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD"
    xcrun stapler staple "$dmg"
  fi
fi
echo "Built $dmg ($version)"
