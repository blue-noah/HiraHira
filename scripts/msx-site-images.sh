#!/usr/bin/env zsh
# Captures the MSX site's images in web/msx/img from the game itself, in the openMSX that emulates
# the V9968 (plan docs/plans/site.md, section 6):
#
#   - msx-<season>.webp, 512 × 424: the reference game with each season at its fullest, every dot
#     doubled, without the border of the screen;
#   - og-msx.jpg, 1200 × 630: the top of the spring capture, every dot five times as big, for social networks.
#
# The files are committed; capture them again by hand when the game's look changes. Requires the
# ROM built by `make -C msx game`, $OPENMSX and $OPENMSX_HOME as msx/tools/openmsx-v9968.sh prints
# them, and ImageMagick 7 with WebP (magick). It takes about two minutes.
set -euo pipefail

root=${0:A:h:h}
img=$root/web/msx/img
shots=$root/msx/build/shots
mkdir -p $shots $img
# Where the 256 × 212 dots of the picture are in the 320 × 240 of the capture.
picture=256x212+32+14

(cd $root/msx && GAME=captures SDL_AUDIODRIVER=dummy ${OPENMSX:?} -machine C-BIOS_MSX2+_V9968 \
  -carta build/hirahira-game.rom -romtype ASCII16 -script tools/game.tcl > /dev/null 2>&1)
number=0
for season in spring summer autumn winter; do
  magick $shots/game-$number.png -crop $picture +repage -filter point -resize 200% -strip -define webp:lossless=true \
    -define webp:method=6 $img/msx-$season.webp
  print "$img/msx-$season.webp: $(( $(wc -c < $img/msx-$season.webp) / 1024 )) KiB"
  number=$(( number + 1 ))
done
magick $shots/game-0.png -crop $picture +repage -filter point -resize 500% -gravity north \
  -crop 1200x630+0+0 +repage -strip -quality 85 $img/og-msx.jpg
print "$img/og-msx.jpg: $(( $(wc -c < $img/og-msx.jpg) / 1024 )) KiB"
# The main site shows two whole screens, border included.
for number name in 0 msx 2 msx-autumn; do
  magick $shots/game-$number.png -filter point -resize 200% -strip -define webp:lossless=true \
    -define webp:method=6 $root/web/site/img/$name.webp
done
