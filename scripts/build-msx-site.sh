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
# The fonts of the page, and EB Garamond, of the game's own words.
cp $root/assets/fonts/OFL.txt $out/licenses/EBGaramond-OFL.txt
cp $root/assets/fonts/{Newsreader,HankenGrotesk}-OFL.txt $out/licenses/
cp $root/assets/fonts/OFL-ShipporiMincho.txt $out/licenses/ShipporiMincho-OFL.txt
(cd $out/rom
  if (( $+commands[sha256sum] )); then sum=(sha256sum); else sum=(shasum -a 256); fi
  $sum hirahira.rom > SHA256SUMS)
$root/scripts/site.sh msx $out $out/rom
read -r sum name < $out/rom/SHA256SUMS
for page in $out/index.html $out/ja/index.html; do
  grep -q "<code class=\"sum\">$sum</code>" $page || { print -u2 "the ROM's checksum is not in $page"; exit 1 }
done

# The play pages frame the player from a folder named after its content, with the ROM: a page never meets
# the player, or the ROM, of another build, and the browser downloads them once (ADR 0052). The licences
# and the source stay in /player/, with a copy of the player for whoever links it.
files=(player/index.html player/bluemsx.js player/bluemsx.wasm player/bluemsx.data rom/hirahira.rom)
build=$out/player-build/new
mkdir -p $build/player $build/rom
for file in $files; do cp $out/$file $build/$file; done
sed -i.bak -e 's|href="licenses/"|href="/player/licenses/"|' -e 's|href="player-source|href="/player/player-source|' $build/player/index.html
rm -f $build/player/index.html.bak
version=$(cd $build && cat $files | shasum -a 256 | cut -c1-12)
mv $build ${build:h}/$version
build=${build:h}/$version
for page in $out/play.html $out/ja/play.html; do
  sed -i.bak "s|src=\"/player/index\.html\"|src=\"/player-build/$version/player/\"|" $page
  rm -f $page.bak
  grep -q "/player-build/$version/" $page || { print -u2 "$page does not frame the player"; exit 1 }
done
[[ $(grep -o 'href="/player/' $build/player/index.html | wc -l) -eq 2 ]] || { print -u2 "the player's links have changed"; exit 1 }
$root/scripts/offline.py $out /player-build/$version/player/ /player-build/$version/player/bluemsx.{js,wasm,data} \
  /player-build/$version/rom/hirahira.rom
node $root/web/cloudflare/policy.mjs $out

print "ready in $out; serve it with  node web/smoke/serve.mjs $out"
