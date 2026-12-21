#!/bin/bash
set -euo pipefail
app="stage/PhotoRelay.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" PhotoRelay.iconset
lipo -create target/{aarch64,x86_64}-apple-darwin/release/PhotoRelay -output "$app/Contents/MacOS/PhotoRelay"
lipo "$app/Contents/MacOS/PhotoRelay" -verify_arch arm64 x86_64
for n in 16 32 128 256 512; do
  sips -z "$n" "$n" icons/icon.png --out "PhotoRelay.iconset/icon_${n}x${n}.png" >/dev/null
  sips -z "$((n*2))" "$((n*2))" icons/icon.png --out "PhotoRelay.iconset/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns PhotoRelay.iconset -o "$app/Contents/Resources/PhotoRelay.icns"
cp mac-info.plist "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
ln -s /Applications stage/Applications
hdiutil create -volname PhotoRelay -srcfolder stage -format UDZO PhotoRelay.dmg
hdiutil verify PhotoRelay.dmg
