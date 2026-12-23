#!/usr/bin/env zsh
# The website's pages, assembled by Zola (issue #98, plan docs/plans/site.md) from the project in
# site/, the game's data and the files of web/site.
#
#   site.sh build <folder> [<Amiga folder> [<disks>]]   writes the pages and stats.js in <folder>, and
#                 those of the Amiga site in the second folder, with the checksums of the two disks
#                 if the folder of their SHA256SUMS is given
#   site.sh compare          says which pages differ from the committed ones of web/site and web/amiga,
#                            but for the fingerprints in the addresses; exits with 1 if any does
#
# It needs Zola 0.23 (`brew install zola`).
set -euo pipefail

root=${0:A:h:h}
site=$root/site
work=$(mktemp -d "${TMPDIR:-/tmp}/hirahira-zola.XXXXXX")
trap '\rm -rf -- "$work"' EXIT

# The first 12 digits of the SHA-256 of the standard input.
fingerprint() { shasum -a 256 | cut -c1-12 }

# The checksums of the disks in folder $1, or none: SHA256SUMS as sha256sum writes it.
disks() {
  local sum name disk
  local -A sums
  [[ -z ${1:-} ]] || while read -r sum name; do sums[$name]=$sum; done < $1/SHA256SUMS
  for disk in hirahira.adf hirahira-extra.adf; do
    [[ -z ${1:-} ]] && continue
    [[ ${sums[$disk]:-} =~ '^[0-9a-f]{64}$' ]] || { print -u2 "no checksum of $disk in $1"; return 1 }
    [[ $(wc -c < $1/$disk) -eq 901120 ]] || { print -u2 "$disk is not an 880 KiB disk"; return 1 }
  done
  {
    print '{'
    [[ -z ${1:-} ]] || print "  \"hirahira.adf\": \"$sums[hirahira.adf]\",\n  \"hirahira-extra.adf\": \"$sums[hirahira-extra.adf]\""
    print '}'
  } > $site/data/disks.json
}

# The game's data, and the fingerprints of the files the pages link to: they go in the addresses, so
# that the files can be cached for a year (web/_headers). The fingerprint of stats.js, which Zola
# writes with the pages, is that of what it is made of.
data() {
  cargo run -q --locked --manifest-path $root/Cargo.toml -p hirahira_assets -- site $work/game
  \cp -f $work/game/game.json $site/data/game.json
  {
    print '{'
    for file in $root/web/site/fonts/*.woff2 $root/web/site/img/*.(webp|jpg) $root/web/amiga/img/*.(webp|jpg) $work/game/flowers/*.svg; do
      name=${file#$root/web/(site|amiga)/}
      print "  \"${name/#$work\/game/img}\": \"$(fingerprint < $file)\","
    done
    print "  \"stats.js\": \"$(cat $site/templates/stats.js.txt $site/data/game.json | fingerprint)\""
    print '}'
  } > $site/data/fingerprints.json
}

# Writes the pages in folder $1, and the Amiga site's in $2 with the disks of $3, with the names
# Cloudflare Pages serves without their extension.
build() {
  disks ${3:-}
  data
  zola --root $site build --output-dir $work/pages --force
  mkdir -p $1
  \cp -f $work/pages/index.html $work/pages/404.html $1/
  \cp -f $work/pages/play/index.html $1/play.html
  \cp -f $work/pages/status/index.html $1/status.html
  \cp -f $work/pages/stats/index.html $1/stats.js
  [[ -n ${2:-} ]] || return 0
  mkdir -p $2/fonts
  \cp -f $work/pages/amiga/index.html $2/
  \cp -f $work/pages/amiga/play/index.html $2/play.html
  \cp -f $work/pages/amiga/not-found/index.html $2/404.html
  \cp -f $1/stats.js $2/
  \cp -f $root/web/site/fonts/*.woff2 $2/fonts/
}

compare() {
  build $work/out/site $work/out/amiga
  local different=0 page
  plain() { sed -E 's/\?v=[0-9a-f]{12}/?v=/g' $1 }
  for page in site/{index,play,status,404}.html site/stats.js amiga/{index,play,404}.html amiga/stats.js; do
    if ! diff <(plain $root/web/$page) <(plain $work/out/$page) > $work/diff; then
      print -u2 "$page differs from web/$page:"
      head -${LINES_SHOWN:-20} $work/diff | cut -c1-400 >&2
      different=1
    fi
  done
  diff -r $root/web/site/img/flowers $work/game/flowers || different=1
  return $different
}

case ${1:-} in
  build) build ${2:?a folder} ${@:3} ;;
  compare)
    compare
    print "the pages are the committed ones"
    ;;
  *) print -u2 "usage: site.sh build <folder> | compare"; exit 1 ;;
esac
