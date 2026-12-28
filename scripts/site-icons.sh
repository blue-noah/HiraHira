#!/usr/bin/env zsh
# Draws the sites' raster icons from their SVG favicons, which are the source and are drawn by
# hand: web/site/favicon.svg, the sakura of the game (crates/hirahira_garden/src/japan.rs), and
# web/amiga/favicon.svg, the same blossom as 32 × 32 pixel art for the Amiga 1200 site, which
# web/msx has too.
#
#   - favicon.ico, for browsers without SVG favicons: 16, 32 and 48 pixels on the main site; 16,
#     32 and 64 on the Amiga and MSX sites, whole multiples of its pixels;
#   - apple-touch-icon.png, 180 × 180 on washi, as iOS wants it without transparency;
#   - icon-192.png, icon-512.png and icon-maskable-512.png for
#     site.webmanifest; the maskable one keeps the blossom in the central safe circle.
#
# The files are committed; run it by hand when a favicon changes. Requires ImageMagick 7 with
# librsvg (magick).
set -euo pipefail

root=${0:A:h:h}
site=$root/web/site
washi='#f4efe6'

if (( ! $+commands[magick] )); then
  print -u2 "error: magick is required (brew install imagemagick)"
  exit 1
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/hirahira-icons.XXXXXX")
trap 'rm -rf -- "$tmp"' EXIT

# render <svg> <viewBox side> <side in pixels> <png>: the SVG drawn at that side, transparent.
# librsvg draws one SVG unit as one pixel at 96 dots per inch.
render() {
  magick -background none -density $(( 96.0 * $3 / $2 )) $1 -resize $3x$3 $4
}

# on_washi <png> <side of the canvas> <png>: centred on an opaque washi square.
on_washi() {
  magick $1 -background $washi -gravity center -extent $2x$2 -flatten $3
}

png() { magick $1 -alpha off -depth 8 -strip -define png:compression-level=9 $2; print "$2: $(wc -c < $2) bytes" }

# The main site: the vector blossom, drawn again at every size.
for side in 16 32 48; do render $site/favicon.svg 64 $side $tmp/site-$side.png; done
magick $tmp/site-16.png $tmp/site-32.png $tmp/site-48.png -type TrueColorAlpha $site/favicon.ico
print "$site/favicon.ico: $(wc -c < $site/favicon.ico) bytes"
render $site/favicon.svg 64 150 $tmp/touch.png; on_washi $tmp/touch.png 180 $tmp/touch-180.png
png $tmp/touch-180.png $site/apple-touch-icon.png
render $site/favicon.svg 64 168 $tmp/b192.png; on_washi $tmp/b192.png 192 $tmp/i192.png
png $tmp/i192.png $site/icon-192.png
render $site/favicon.svg 64 448 $tmp/b512.png; on_washi $tmp/b512.png 512 $tmp/i512.png
png $tmp/i512.png $site/icon-512.png
render $site/favicon.svg 64 400 $tmp/m512.png; on_washi $tmp/m512.png 512 $tmp/im512.png
png $tmp/im512.png $site/icon-maskable-512.png

# The Amiga and the MSX sites: pixel art, so only whole multiples of its 32 pixels stay sharp; 16
# halves it.
for pixels in $root/web/amiga $root/web/msx; do
  render $pixels/favicon.svg 32 32 $tmp/pixels-32.png
  magick $tmp/pixels-32.png -filter box -resize 16x16 $tmp/pixels-16.png
  magick $tmp/pixels-32.png -filter point -resize 64x64 $tmp/pixels-64.png
  magick $tmp/pixels-16.png $tmp/pixels-32.png $tmp/pixels-64.png -type TrueColorAlpha $pixels/favicon.ico
  print "$pixels/favicon.ico: $(wc -c < $pixels/favicon.ico) bytes"
  magick $tmp/pixels-32.png -filter point -resize 160x160 $tmp/pixels-160.png
  on_washi $tmp/pixels-160.png 180 $tmp/pixels-touch.png
  png $tmp/pixels-touch.png $pixels/apple-touch-icon.png
  for icon in 192:160:icon-192 512:448:icon-512 512:384:icon-maskable-512; do
    parts=(${(s.:.)icon})
    magick $tmp/pixels-32.png -filter point -resize $parts[2]x$parts[2] $tmp/pixels-icon.png
    on_washi $tmp/pixels-icon.png $parts[1] $tmp/pixels-app.png
    png $tmp/pixels-app.png $pixels/$parts[3].png
  done
done
