#!/usr/bin/env zsh
# Prepara gli sfondi per il browser in assets/build/web (ADR 0007 e 0017): dai dipinti originali,
# 1280 × 720 come quelli in QOI, in WebP con perdita a qualità 82: tutti quelli in
# assets/art/backgrounds, uno per stagione di ogni arena (ADR 0022). I file generati si versionano;
# si rigenerano a mano quando cambiano i dipinti. Richiede ImageMagick 7 con WebP (magick).
set -euo pipefail

root=${0:A:h:h}
art=$root/assets/art/backgrounds
out=$root/assets/build/web

if (( ! $+commands[magick] )); then
  print -u2 "errore: serve magick (brew install imagemagick)"
  exit 1
fi

mkdir -p $out
for painting in $art/*.jpeg; do
  webp=$out/${painting:t:r}.webp
  magick $painting -colorspace sRGB -filter Lanczos -resize '1280x720!' -strip \
    -quality 82 -define webp:method=6 $webp
  print "$webp: $(( $(wc -c < $webp) / 1024 )) KiB"
done
