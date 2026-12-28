#!/usr/bin/env zsh
# Cuts the fonts of the website, those of the atlas (ADR 0051), to the characters its pages use, as
# WOFF2. The result is committed in web/site/fonts, and scripts/site.sh copies to the Amiga and MSX
# sites the ones they use (ADR 0053); the generator gives each address a fingerprint of its content
# (?v=…), so a new cut reaches every visitor at once. Run it by hand when a font or the characters change.
#
# Requires uv: fonttools is pinned, and runs without installing anything. The output does not depend on
# the machine.
set -euo pipefail

root=${0:A:h:h}
if (( ! $+commands[uv] )); then
  print -u2 "error: uv is required (https://docs.astral.sh/uv/)"
  exit 1
fi

# The whole fonts are 30 MB and stay out of the repository, so each is fetched once, from a fixed commit
# of Google Fonts, and checked.
commit=4204ca9500c349f673352c3534522062e42e3f98
whole=${XDG_CACHE_HOME:-$HOME/.cache}/hirahira/fonts
mkdir -p $whole
while read -r sum name address; do
  if [[ ! -f $whole/$name ]]; then
    curl -gfsSL -o $whole/$name https://raw.githubusercontent.com/google/fonts/$commit/ofl/$address
  fi
  print "$sum  $whole/$name" | shasum -a 256 -c - > /dev/null || { print -u2 "error: $whole/$name is not the font expected"; exit 1 }
done <<'FONTS'
8a08d13f8a6c0d51be379a60af84f945f65369a67e509ee3c3bdcc421254d7c1 Newsreader.ttf newsreader/Newsreader%5Bopsz,wght%5D.ttf
796668611f80b64d5adf182fde3b6f29ed83b4e7cbec7b96937e84ac01364792 Newsreader-Italic.ttf newsreader/Newsreader-Italic%5Bopsz,wght%5D.ttf
813b3f8fa0965405669a89b38e51bbefd95eef6b8e20d1cb2d8c10cce062662f HankenGrotesk.ttf hankengrotesk/HankenGrotesk%5Bwght%5D.ttf
769b5269f0f9bc6534b352c0e6bd856a566e03ff788f107191c2d835863570b2 ShipporiMincho-Regular.ttf shipporimincho/ShipporiMincho-Regular.ttf
b88fd5138c77c1359406051786d45c88ab34e2040c6dfa385f00a4e17edaab52 ShipporiAntique-Regular.ttf shipporiantique/ShipporiAntique-Regular.ttf
FONTS
uv run -q --no-project --with 'fonttools[woff]==4.60.2' python ${0:A:h}/site-fonts.py $whole $root
