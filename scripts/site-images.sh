#!/usr/bin/env zsh
# Prepares the website's raster images in web/site/img from the game itself; the blossoms are SVGs
# written by scripts/site.sh and are not made here.
#
#   - garden-<season>-<width>.avif: the atlas's captures (ADR 0051), four frames of one game that
#     starts in spring, drawn at 2560 × 1440: the browser picks a width from the srcset;
#   - <season>.webp, 960 × 640: the season captures for browsers without AVIF, search engines and the
#     Markdown pages. The snapshot example plays with all six blossoms,
#     wisteria included, and its gardener, a calm automatic player, and draws the frame at tick
#     16800 at 1920 × 1280: a field two thirds full, with a rare blossom in it and the garden growing
#     at its foot. The seasons passed by then make whole years, so the season shown is the one the game starts
#     in; the game is the same in every season, so the four captures match;
#   - spring-480.webp, spring-1600.webp, mac.webp, mac-480.webp and mac-1600.webp: the same frame for the switch of the
#     machines;
#   - og-image.jpg, 1200 × 630: the same frame in spring, drawn at 2400 × 1260, for social networks;
#   - pond.webp and pond-480.webp: the title pond (ADR 0028) at 960 × 540 and 480 × 270, drawn by
#     the title example at 1440 × 810, the frame 15 seconds in.
#
# The files are committed; regenerate them by hand when the game's look changes. Requires
# ImageMagick 7 with WebP and AVIF (magick) and the GPU the examples draw with.
#
#   - app-wide.webp, app-narrow.webp, app-wide-pond.webp and app-narrow-pond.webp: the screenshots of
#     the installable app (ADR 0052), 1280 × 720 and 720 × 1280. `site-images.sh app` makes only these.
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

# The frame of the captures in the season $1, drawn at $2 × $3, saved as $4.
capture() {
  cargo run --release -q --manifest-path $root/Cargo.toml -p hirahira_render --example snapshot -- \
    $tmp/$1-$2 $2 $3 $1 6 16800 >/dev/null
  cp $tmp/$1-$2/*-16800-$1-playing.png $4
}

# The app's screenshots.
capture spring 1920 1080 $tmp/app-wide.png
capture spring 1080 1920 $tmp/app-narrow.png
cargo run --release -q --manifest-path $root/Cargo.toml -p hirahira_render --example title -- $tmp 1920 1080 >/dev/null
mv $tmp/title-wide-15.png $tmp/app-wide-pond.png
cargo run --release -q --manifest-path $root/Cargo.toml -p hirahira_render --example title -- $tmp 1080 1920 >/dev/null
mv $tmp/title-wide-15.png $tmp/app-narrow-pond.png
for picture in app-wide app-wide-pond; do webp $tmp/$picture.png 1280x720 80 $img/$picture.webp; done
for picture in app-narrow app-narrow-pond; do webp $tmp/$picture.png 720x1280 80 $img/$picture.webp; done
[[ ${1:-} == app ]] && exit

for season in spring summer autumn winter; do
  capture $season 1920 1280 $tmp/$season.png
  webp $tmp/$season.png 960x640 80 $img/$season.webp
done

# The tick at which each season of the game that starts in spring is captured.
for frame in spring:15577 summer:21285 autumn:8400 winter:14729; do
  season=${frame%:*}
  cargo run --release -q --manifest-path $root/Cargo.toml -p hirahira_render --example snapshot -- \
    $tmp/garden 2560 1440 spring 6 ${frame#*:} >/dev/null
  for width in 800 1280 1760 2560; do
    file=$img/garden-$season-$width.avif
    magick $tmp/garden/*-${frame#*:}-$season-*.png -colorspace sRGB -filter Lanczos -resize ${width}x -strip \
      -quality 58 -define heic:speed=2 $file
    print "$file: $(( $(wc -c < $file) / 1024 )) KiB"
  done
done

# Bigger, for the switch of the machines: spring for the browser, autumn at the Mac's 16:10.
webp $tmp/spring.png 480x320 80 $img/spring-480.webp
webp $tmp/spring.png 1600x1067 78 $img/spring-1600.webp
capture autumn 1920 1200 $tmp/mac.png
webp $tmp/mac.png 1600x1000 78 $img/mac-1600.webp
webp $tmp/mac.png 960x600 80 $img/mac.webp
webp $tmp/mac.png 480x300 80 $img/mac-480.webp

capture spring 2400 1260 $tmp/og.png
magick $tmp/og.png -colorspace sRGB -alpha off -filter Lanczos -resize 1200x630 -strip -quality 82 $img/og-image.jpg
print "$img/og-image.jpg: $(( $(wc -c < $img/og-image.jpg) / 1024 )) KiB"

cargo run --release -q --manifest-path $root/Cargo.toml -p hirahira_render --example title -- $tmp 1440 810 >/dev/null
webp $tmp/title-wide-15.png 960x540 82 $img/pond.webp
webp $tmp/title-wide-15.png 480x270 80 $img/pond-480.webp
