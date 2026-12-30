#!/usr/bin/env zsh
# Builds HiraHira for the browser in web/dist.
# Requires the wasm32-unknown-unknown target and wasm-bindgen-cli of the same version as the
# wasm-bindgen crate in Cargo.lock. If wasm-opt (binaryen) is present, it shrinks the wasm with -Oz;
# without it, the package works but is heavier. With HIRAHIRA_WASM_OPT=required its absence is an
# error, as in CI. The backgrounds are not in the wasm: they are copied next to the game in
# web/dist/backgrounds, all those in assets/build/web, one per season of each arena, and their
# content gives the version in their address (ADR 0017 and 0022).
set -euo pipefail

root=${0:A:h:h}
out=$root/web/dist
target=${CARGO_TARGET_DIR:-$root/target}
backgrounds=($root/assets/build/web/*.webp)

if (( ! $+commands[wasm-opt] )) && [[ ${HIRAHIRA_WASM_OPT:-} == required ]]; then
  print -u2 "error: wasm-opt not found, but HIRAHIRA_WASM_OPT=required"
  exit 1
fi

# The backgrounds version changes when a painting changes: the game puts it in their address,
# and the browser can cache them forever (web/_headers).
export HIRAHIRA_BACKGROUNDS_VERSION=$(cat $backgrounds | shasum -a 256 | cut -c1-12)

cargo build --profile web --locked --package hirahira --target wasm32-unknown-unknown --manifest-path $root/Cargo.toml
rm -rf $out
wasm-bindgen --target web --no-typescript --out-dir $out \
  $target/wasm32-unknown-unknown/web/hirahira.wasm

wasm=$out/hirahira_bg.wasm
if (( $+commands[wasm-opt] )); then
  # -Oz also removes the names section: errors in the console show indices, not functions.
  wasm-opt -Oz $wasm -o $wasm.opt
  mv $wasm.opt $wasm
else
  print -u2 "warning: wasm-opt not found, the wasm stays heavier (brew install binaryen)"
fi

# The site: the landing page (index.html), the game (play.html) and the images.
cp -R $root/web/site/. $out/
cp $root/web/_headers $root/web/_redirects $out/
# The menu letters come from EB Garamond: its licence travels with the game (ADR 0021), and those of
# the pages' fonts with the pages (ADR 0051).
mkdir -p $out/licenses
cp $root/assets/fonts/OFL.txt $out/licenses/EBGaramond-OFL.txt
cp $root/assets/fonts/{ShipporiAntique,Newsreader,HankenGrotesk}-OFL.txt $out/licenses/
cp $root/assets/fonts/OFL-ShipporiMincho.txt $out/licenses/ShipporiMincho-OFL.txt
# JS and wasm go together: they end up in a folder named after the build's fingerprint, which the
# browser can cache forever. Only the pages, which name them, are revalidated on every visit.
version=$(cat $out/hirahira.js $wasm | shasum -a 256 | cut -c1-12)
mkdir -p $out/v/$version
mv $out/hirahira.js $wasm $out/v/$version/
sed -i.bak -e "s|\./hirahira\.js|/v/$version/hirahira.js|g" -e "s|\./hirahira_bg\.wasm|/v/$version/hirahira_bg.wasm|g" $out/play.html
rm -f $out/play.html.bak
for file in hirahira.js hirahira_bg.wasm; do
  grep -q "/v/$version/$file" $out/play.html || { print -u2 "error: play.html does not name ./$file"; exit 1 }
done
mkdir -p $out/backgrounds
cp $backgrounds $out/backgrounds/
# The service worker, with the list of what it keeps (ADR 0052): the game's code and its paintings,
# besides what the page itself names.
kept=(/v/$version/hirahira.js /v/$version/hirahira_bg.wasm)
for background in $backgrounds; do kept+="/backgrounds/${background:t}?v=$HIRAHIRA_BACKGROUNDS_VERSION"; done
$root/scripts/offline.py $out $kept
# Last, when the pages do not change any more: their scripts in the policy (ADR 0055).
node $root/web/cloudflare/policy.mjs $out
print "ready in $out, version $version, backgrounds $HIRAHIRA_BACKGROUNDS_VERSION ($(( $(wc -c < $out/v/$version/hirahira_bg.wasm) / 1024 )) KiB of wasm): serve it with  python3 -m http.server -d $out 8080"
