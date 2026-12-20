#!/usr/bin/env zsh
# Prepares the website's raster images in web/site/img from the game itself; the blossoms are SVGs
# written by the generator (crates/hirahira_site) and are not made here.
#
#   - <season>.webp, 960 × 640, and <season>-480.webp: the season captures, halved for phones so
#     that the pages can offer both in a srcset. The snapshot example plays its automatic game with
#     all six blossoms, wisteria included, and draws it at 1920 × 1280; the capture is the frame 50
#     seconds in (tick 3000), a full field in the game's second season, so each run starts in the
#     season before the one wanted. The game is the same in every season, so the four match;
#   - og-image.jpg, 1200 × 630: the same frame in spring, drawn at 2400 × 1260, for social networks;
#   - pond.webp and pond-480.webp: the title pond (ADR 0028) at 960 × 540 and 480 × 270, drawn by
#     the title example at 1440 × 810, the frame 15 seconds in.
#
# The files are committed; regenerate them by hand when the game's look changes. Requires
# ImageMagick 7 with WebP (magick) and the GPU the examples draw with.
set -euo pipefail

root=${0:A:h:h}
img=$root/web/site/img

if (( ! $+commands[magick] )); then
  print -u2 "error: magick is required (brew install imagemagick)"
  exit 1
fi

webp() {
  magick $1 -colorspace sRGB -filter Lanczos -resize $2 -strip -quality ${3:-80} -define webp:method=6 $4
  print "$4: $(( $(wc -c < $4) / 1024 )) KiB"
}

tmp=$(mktemp -d "${TMPDIR:-/tmp}/hirahira-site.XXXXXX")
trap 'rm -rf -- "$tmp"' EXIT

# The frame 50 seconds in, in the season after $1, drawn at $2 × $3, saved as $4.
capture() {
  cargo run --release -q --manifest-path $root/Cargo.toml -p hirahira_render --example snapshot -- \
    $tmp/$1-$2 $2 $3 $1 6 >/dev/null
  cp $tmp/$1-$2/*-03000-*.png $4
}

for season previous in spring winter summer spring autumn summer winter autumn; do
  capture $previous 1920 1280 $tmp/$season.png
  webp $tmp/$season.png 960x640 80 $img/$season.webp
  webp $tmp/$season.png 480x320 80 $img/$season-480.webp
done

capture winter 2400 1260 $tmp/og.png
magick $tmp/og.png -colorspace sRGB -alpha off -filter Lanczos -resize 1200x630 -strip -quality 82 $img/og-image.jpg
print "$img/og-image.jpg: $(( $(wc -c < $img/og-image.jpg) / 1024 )) KiB"

cargo run --release -q --manifest-path $root/Cargo.toml -p hirahira_render --example title -- $tmp 1440 810 >/dev/null
webp $tmp/title-wide-15.png 960x540 82 $img/pond.webp
webp $tmp/title-wide-15.png 480x270 80 $img/pond-480.webp
