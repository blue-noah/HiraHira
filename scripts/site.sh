#!/usr/bin/env zsh
# The websites' pages, assembled by Zola (plan docs/plans/site.md) from the project in site/, the
# game's data and the images of web/site and web/amiga.
#
#   site.sh write                    writes the pages, stats.js and the blossoms' pictures in web/site
#                                    and web/amiga, and the game's data in site/data/game.json
#   site.sh check                    changes nothing, and says which of those files differ from what
#                                    it would write; exits with 1 if any does
#   site.sh amiga <folder> <disks>   writes the Amiga site's pages in <folder>, with the checksums of
#                                    the two disks in <disks>, from their SHA256SUMS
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
  if [[ -z ${1:-} ]]; then
    print '{}' > $site/data/disks.json
    return
  fi
  while read -r sum name; do sums[$name]=$sum; done < $1/SHA256SUMS
  for disk in hirahira.adf hirahira-extra.adf; do
    [[ ${sums[$disk]:-} =~ '^[0-9a-f]{64}$' ]] || { print -u2 "no checksum of $disk in $1"; return 1 }
    [[ $(wc -c < $1/$disk) -eq 901120 ]] || { print -u2 "$disk is not an 880 KiB disk"; return 1 }
  done
  print "{\"hirahira.adf\": \"$sums[hirahira.adf]\", \"hirahira-extra.adf\": \"$sums[hirahira-extra.adf]\"}" \
    > $site/data/disks.json
}

# The fingerprints of the files the pages link to: they go in the addresses, so that the files can be
# cached for a year (web/_headers). That of stats.js, which Zola writes with the pages, comes after.
fingerprints() {
  local file name
  print '{'
  for file in $root/web/site/fonts/*.woff2 $root/web/(site|amiga)/img/*.(webp|jpg) $work/game/flowers/*.svg; do
    name=${file#$root/web/(site|amiga)/}
    print "  \"${name/#$work\/game/img}\": \"$(fingerprint < $file)\","
  done
  print '  "stats.js": "STATS"'
  print '}'
}

# Builds the files to publish in $work/site and $work/amiga, with the disks of folder $1 if given.
# Cloudflare Pages serves play.html at /play.
build() {
  local pages=$work/pages stats
  disks ${1:-}
  cargo run -q --locked --manifest-path $root/Cargo.toml -p hirahira_assets -- site $work/game
  \cp -f $work/game/game.json $site/data/game.json
  fingerprints > $site/data/fingerprints.json
  zola --root $site build --output-dir $pages --force > $work/log || { cat $work/log >&2; return 1 }
  stats=$(fingerprint < $pages/stats/index.html)
  put() { mkdir -p ${2:h}; sed "s/stats\.js?v=STATS/stats.js?v=$stats/g" $pages/$1/index.html > $2 }
  put . $work/site/index.html
  put play $work/site/play.html
  put status $work/site/status.html
  put stats $work/site/stats.js
  \cp -f $pages/404.html $work/site/404.html
  mkdir -p $work/site/img
  \cp -Rf $work/game/flowers $work/site/img/flowers
  put amiga $work/amiga/index.html
  put amiga/play $work/amiga/play.html
  put amiga/not-found $work/amiga/404.html
  put stats $work/amiga/stats.js
  mkdir -p $work/amiga/fonts
  \cp -f $root/web/site/fonts/*.woff2 $work/amiga/fonts/
}

write() {
  build
  \rm -rf -- $root/web/site/img/flowers
  \cp -Rf $work/site $work/amiga $root/web/
}

check() {
  local out_of_date=0 file
  \cp -f $site/data/game.json $work/game.json
  build
  \cp -f $site/data/game.json $work/new.json
  \cp -f $work/game.json $site/data/game.json
  differ() {
    diff $1 $2 > $work/diff 2>&1 && return
    print -u2 "${1#$root/} is out of date:"
    head -${LINES_SHOWN:-10} $work/diff | cut -c1-300 >&2
    out_of_date=1
  }
  differ $site/data/game.json $work/new.json
  for file in $work/(site|amiga)/**/*(.); do differ $root/web/${file#$work/} $file; done
  for file in $root/web/site/img/flowers/*(.); do
    [[ -e $work/site/img/flowers/${file:t} ]] || { print -u2 "${file#$root/}: no blossom uses it"; out_of_date=1 }
  done
  return $out_of_date
}

case ${1:-} in
  write) write ;;
  check) check || { print -u2 "run  make site"; exit 1 } ;;
  amiga)
    out=${2:?the folder of the site}
    build ${3:?the folder of the disks}
    \cp -Rf $work/amiga/. $out/
    ;;
  *) print -u2 "usage: site.sh write | check | amiga <folder> <disks>"; exit 1 ;;
esac
