#!/usr/bin/env zsh
# Prepares the website's raster images in web/site/img; the blossoms are SVGs written by the
# generator (crates/hirahira_site) and are not made here.
#
#   - <season>-480.webp: the season captures, <season>.webp at 960 × 640, halved for phones, so
#     that the pages can offer both in a srcset;
#   - pond.webp and pond-480.webp: the title pond (ADR 0028) at 960 × 540 and 480 × 270, drawn by
#     the title example at 1440 × 810, the frame 15 seconds in.
#
# The files are committed; regenerate them by hand when a capture or the pond changes. Requires
# ImageMagick 7 with WebP (magick) and, for the pond, the GPU the title example draws with.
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

for season in spring summer autumn winter; do
  webp $img/$season.webp 480x320 80 $img/$season-480.webp
done

tmp=$(mktemp -d "${TMPDIR:-/tmp}/hirahira-pond.XXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
cargo run --release -q --manifest-path $root/Cargo.toml -p hirahira_render --example title -- $tmp 1440 810 >/dev/null
webp $tmp/title-wide-15.png 960x540 82 $img/pond.webp
webp $tmp/title-wide-15.png 480x270 80 $img/pond-480.webp
