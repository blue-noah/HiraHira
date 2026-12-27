#!/usr/bin/env zsh
# Captures the Amiga site's images in web/amiga/img from the game itself, in Copperline (plan
# docs/plans/site.md, section 5):
#
#   - amiga-<season>.webp, 716 × 540, and amiga-<season>-480.webp: the game playing the reference
#     game by itself (DEMO <SEASON>) on the A1200 with the 68030 of amiga/a1200.toml and the AROS
#     ROM, 26 emulated seconds in, as Copperline shows the PAL screen;
#   - og-amiga.jpg, 1200 × 630: the spring capture, for social networks.
#
# The files are committed; capture them again by hand when the game's look changes. Requires the
# game built by `make -C amiga game`, Copperline ($COPPERLINE, or the macOS application) and
# ImageMagick 7 with WebP (magick).
set -euo pipefail

root=${0:A:h:h}
img=$root/web/amiga/img
copperline=${COPPERLINE:-/Applications/Copperline.app/Contents/MacOS/copperline}
work=$(mktemp -d)
trap 'rm -rf $work' EXIT

for season in spring summer autumn winter; do
  (cd $root/amiga && $copperline --config a1200.toml --noaudio --run-stack 12288 --run build/game/HiraHira \
    --run-args "DEMO ${(U)season}" --screenshot-after 26 $work/$season.png > /dev/null 2>&1)
  magick $work/$season.png -alpha off -strip -quality 82 -define webp:method=6 $img/amiga-$season.webp
  magick $work/$season.png -alpha off -filter Lanczos -resize 480x -strip -quality 80 -define webp:method=6 \
    $img/amiga-$season-480.webp
  print "$img/amiga-$season.webp: $(( $(wc -c < $img/amiga-$season.webp) / 1024 )) KiB"
done
magick $work/spring.png -alpha off -filter Lanczos -resize 1200x -gravity center -crop 1200x630+0+0 +repage \
  -strip -quality 82 $img/og-amiga.jpg
print "$img/og-amiga.jpg: $(( $(wc -c < $img/og-amiga.jpg) / 1024 )) KiB"
# The main site shows the spring capture too.
cp $img/amiga-spring.webp $root/web/site/img/amiga.webp
