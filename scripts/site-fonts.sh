#!/usr/bin/env zsh
# Subsets EB Garamond Regular, the game's font (ADR 0021), for the website's headings: the Latin
# range that English needs, the macron vowels of the romanised Japanese names (Rengyō, Rindō,
# Shūmeigiku) and the typographic punctuation the pages use, as WOFF2. The result is committed in
# web/site/fonts; the generator gives its address a fingerprint of its content (?v=…), so a new
# subset reaches every visitor at once. Regenerate it by hand when the font or the range changes.
#
# Requires uv: pyftsubset comes from fonttools, pinned, and runs through uvx without installing
# anything. The output does not depend on the machine.
set -euo pipefail

root=${0:A:h:h}
font=$root/assets/fonts/EBGaramond-Regular.ttf
out=$root/web/site/fonts/eb-garamond-latin.woff2

if (( ! $+commands[uvx] )); then
  print -u2 "error: uvx is required (https://docs.astral.sh/uv/)"
  exit 1
fi

# Must match the unicode-range of the @font-face rule in crates/hirahira_site/templates/site.css.
unicodes=(
  U+0000-00FF                       # Basic Latin and Latin-1
  U+0131 U+0152-0153                # dotless i, Œ œ
  U+014C-014D U+016A-016B           # Ō ō Ū ū
  U+02BB-02BC U+02C6 U+02DA U+02DC  # modifier letters
  U+0304 U+0308 U+0329              # combining macron, diaeresis, vertical line below
  U+2000-206F                       # general punctuation: dashes, quotes, ellipsis
  U+20AC U+2122 U+2212 U+2215       # € ™ − ∕
  U+FEFF U+FFFD
)

mkdir -p ${out:h}
uvx --from 'fonttools[woff]==4.60.2' pyftsubset $font \
  --unicodes=${(j:,:)unicodes} \
  --layout-features='kern,liga,clig,calt,onum,lnum,pnum,tnum,case' \
  --flavor=woff2 --no-hinting --desubroutinize \
  --name-IDs='*' --name-languages='*' --drop-tables+=DSIG \
  --output-file=$out
print "$out: $(( $(wc -c < $out) / 1024 )) KiB"
