#!/bin/zsh
# Builds HiraHira.app for Macs with Apple silicon, in target/mac, and a zip of it to pass on.
#
# Usage: scripts/mac-app.sh
#
# The app is one program with everything inside it, its icon and its description (ADR 0049). It is signed
# only "ad hoc", which Apple silicon asks of every program: without a Developer ID and Apple's
# notarisation, a Mac that downloads it refuses to open it until its owner allows it in System Settings.
# The icon is drawn from the site's favicon, and needs ImageMagick 7 (magick).
set -euo pipefail

cd ${0:A:h}/..
readonly work=$PWD/target/mac target=aarch64-apple-darwin
readonly app=$work/HiraHira.app
readonly version=$(cargo metadata --no-deps --format-version 1 --locked |
  python3 -c 'import json, sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "hirahira"))')
readonly oldest=$(plutil -extract LSMinimumSystemVersion raw macos/Info.plist)
(( $+commands[magick] )) || { print -u2 "magick is required (brew install imagemagick)"; exit 1 }

rm -rf $app $work/HiraHira.iconset
mkdir -p $app/Contents/MacOS $app/Contents/Resources $work/HiraHira.iconset

# The icon: the blossom on the washi, in the rounded square of the Mac's icons, 824 pixels of 1024.
magick -size 1024x1024 xc:none -fill '#f4efe6' -draw 'roundrectangle 100,100 923,923 185,185' \
  \( -background none -density 960 web/site/favicon.svg -resize 640x640 \) -gravity center -composite $work/icon.png
# Each side once, 8 bits per channel: ImageMagick would write 16, four times the size.
for side in 16 32 128 256 512; do
  magick $work/icon.png -resize $(( side * 2 ))x -depth 8 -strip -define png:compression-level=9 $work/HiraHira.iconset/icon_${side}x$side@2x.png
done
iconutil --convert icns --output $app/Contents/Resources/HiraHira.icns $work/HiraHira.iconset

# Without the folders of whoever builds it, which the messages of a panic would carry.
RUSTFLAGS="--remap-path-prefix=$PWD=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$HOME=home" \
  MACOSX_DEPLOYMENT_TARGET=$oldest cargo build --release --locked --package hirahira --target $target
cp target/$target/release/hirahira $app/Contents/MacOS/
cp macos/Info.plist $app/Contents/
plutil -replace CFBundleShortVersionString -string $version $app/Contents/Info.plist
plutil -replace CFBundleVersion -string $version $app/Contents/Info.plist
cp LICENSE assets/fonts/OFL.txt $app/Contents/Resources/

if grep -qaF -- $HOME $app/Contents/MacOS/hirahira; then
  print -u2 "the program still names $HOME"
  exit 1
fi

codesign --sign - --force $app
codesign --verify --strict $app
rm -f $work/HiraHira.zip
ditto -c -k --keepParent $app $work/HiraHira.zip
print "$app: $(du -sh $app | cut -f1), zip $(du -h $work/HiraHira.zip | cut -f1)"
