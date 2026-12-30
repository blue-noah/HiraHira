#!/usr/bin/env zsh
# Builds the Amiga 1200 site for publishing in web/amiga-dist (plan docs/plans/site.md, section 5):
# the disks with their SHA256SUMS, the committed pages of web/amiga written again with the disks'
# sizes and checksums, and the player, Copperline's single-file web page with the AROS ROM and both
# disks inside.
#
# Usage: scripts/build-amiga-site.sh <folder with hirahira.adf and hirahira-extra.adf> <Copperline checkout>
#
# The disks come from `make -C amiga adf`; the Copperline checkout is the tagged release the CI
# pins, whose tools/publish-web builds the emulator for wasm32-unknown-unknown with wasm-bindgen
# and, if it is installed, wasm-opt. It needs Zola and Python 3.11 or later ($PYTHON, python3 by
# default). With COPPERLINE_BUILT=1 the emulator already in the checkout's
# crates/copperline-web/pkg is packed as it is: CI puts there the official web build of the release.
set -euo pipefail

root=${0:A:h:h}
disks=${1:?the folder of the disks}
disks=${disks:A}
copperline=${2:?the Copperline checkout}
copperline=${copperline:A}
out=$root/web/amiga-dist
python=${PYTHON:-python3}

rm -rf $out
cp -R $root/web/amiga/. $out/
mkdir -p $out/disks $out/player $out/licenses
cp $disks/hirahira.adf $disks/hirahira-extra.adf $out/disks/
# The fonts of the page, and EB Garamond, of the game's own words.
cp $root/assets/fonts/OFL.txt $out/licenses/EBGaramond-OFL.txt
cp $root/assets/fonts/{Newsreader,HankenGrotesk}-OFL.txt $out/licenses/
cp $root/assets/fonts/OFL-ShipporiMincho.txt $out/licenses/ShipporiMincho-OFL.txt

# The disks' checksums, as sha256sum writes them (shasum on macOS); then the pages again, with
# the disks' sizes and those checksums.
(cd $out/disks
  if (( $+commands[sha256sum] )); then sum=(sha256sum); else sum=(shasum -a 256); fi
  $sum hirahira.adf hirahira-extra.adf > SHA256SUMS)
$root/scripts/site.sh amiga $out $out/disks
while read -r sum disk; do
  grep -q "<code class=\"sum\">$sum</code>" $out/index.html || { print -u2 "$disk: its checksum is not in the page"; exit 1 }
done < $out/disks/SHA256SUMS

# The player. The packer takes disk 1 from beside the manifest.
work=$(mktemp -d)
trap 'rm -rf $work' EXIT
cp $root/scripts/amiga-player.toml $work/hirahira.toml
cp $out/disks/hirahira.adf $work/
(cd $copperline && $python tools/publish-web --manifest $work/hirahira.toml \
  --disk $out/disks/hirahira-extra.adf --drives 2 --joystick off --out $out/player/hirahira.html \
  ${COPPERLINE_BUILT:+--skip-build})

# The play page frames the player from a folder named after its content: a page never meets the player
# of another build, and the browser downloads it once (ADR 0052). /player/ stays for whoever links it.
version=$(shasum -a 256 < $out/player/hirahira.html | cut -c1-12)
mkdir -p $out/player-build/$version
cp $out/player/hirahira.html $out/player-build/$version/
sed -i.bak "s|src=\"/player/hirahira\.html\"|src=\"/player-build/$version/hirahira\"|" $out/play.html
rm -f $out/play.html.bak
grep -q "/player-build/$version/" $out/play.html || { print -u2 "play.html does not frame the player"; exit 1 }
$root/scripts/offline.py $out /player-build/$version/hirahira
node $root/web/cloudflare/policy.mjs $out

print "ready in $out: $(( $(wc -c < $out/player/hirahira.html) / 1024 )) KiB of player; serve it with  node web/smoke/serve.mjs $out"
