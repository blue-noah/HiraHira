#!/usr/bin/env zsh
# Builds the MSX site for publishing in web/msx-dist (plan docs/plans/site.md, section 6): the ROM
# with its SHA256SUMS, the committed pages of web/msx written again with its checksum, and the player.
#
# Usage: scripts/build-msx-site.sh <hirahira-game.rom> <folder of the player>
#
# The ROM comes from `make -C msx game`, the player from scripts/build-msx-player.sh. It needs Zola.
set -euo pipefail

root=${0:A:h:h}
rom=${1:?the ROM}
rom=${rom:A}
player=${2:?the folder of the player}
player=${player:A}
out=$root/web/msx-dist

rm -rf $out
cp -R $root/web/msx/. $out/
mkdir -p $out/rom $out/licenses
cp $rom $out/rom/hirahira.rom
cp -R $player $out/player
cp $root/assets/fonts/OFL.txt $out/licenses/EBGaramond-OFL.txt
(cd $out/rom
  if (( $+commands[sha256sum] )); then sum=(sha256sum); else sum=(shasum -a 256); fi
  $sum hirahira.rom > SHA256SUMS)
$root/scripts/site.sh msx $out $out/rom
read -r sum name < $out/rom/SHA256SUMS
grep -q "<code class=\"sum\">$sum</code>" $out/index.html || { print -u2 "the ROM's checksum is not in the page"; exit 1 }
print "ready in $out; serve it with  node web/smoke/serve.mjs $out"
