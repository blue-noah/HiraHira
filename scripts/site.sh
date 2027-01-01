#!/usr/bin/env zsh
# The websites' pages, assembled by Zola (plan docs/plans/site.md) from the project in site/, the
# game's data and the images of web/site, web/amiga and web/msx.
#
#   site.sh write                    writes the pages, stats.js and the blossoms' pictures in web/site,
#                                    web/amiga and web/msx, and the game's data in site/data/game.json
#   site.sh check                    changes nothing, and says which of those files differ from what
#                                    it would write; exits with 1 if any does
#   site.sh amiga <folder> <disks>   writes the Amiga site's pages in <folder>, with the checksums of
#                                    the two disks in <disks>, from their SHA256SUMS
#   site.sh msx <folder> <rom>       writes the MSX site's pages in <folder>, with the checksum of the
#                                    ROM in <rom>, from its SHA256SUMS
#
# It needs Zola 0.23 (`brew install zola`) and Python 3.
set -euo pipefail

root=${0:A:h:h}
site=$root/site
work=$(mktemp -d "${TMPDIR:-/tmp}/hirahira-zola.XXXXXX")
trap '\rm -rf -- "$work"' EXIT

# The first 12 digits of the SHA-256 of the standard input.
fingerprint() { shasum -a 256 | cut -c1-12 }

# The checksums of what folder $1 has to download, or none: SHA256SUMS as sha256sum writes it. The
# other arguments are the files that must be there, each with its size.
downloads() {
  local sum name entries=()
  local -A sums
  if [[ -z ${1:-} ]]; then
    print '{}' > $site/data/downloads.json
    return
  fi
  while read -r sum name; do sums[$name]=$sum; done < $1/SHA256SUMS
  local folder=$1 size
  shift
  for name size in $@; do
    [[ ${sums[$name]:-} =~ '^[0-9a-f]{64}$' ]] || { print -u2 "no checksum of $name in $folder"; return 1 }
    [[ $(wc -c < $folder/$name) -eq $size ]] || { print -u2 "$name is not of $size bytes"; return 1 }
    entries+="\"$name\": \"$sums[$name]\""
  done
  print "{${(j:, :)entries}}" > $site/data/downloads.json
}

# The fingerprints of the files the pages link to: they go in the addresses, so that the files can be
# cached for a year (web/_headers). That of stats.js, which Zola writes with the pages, comes after.
fingerprints() {
  local file name
  print '{'
  for file in $root/web/site/fonts/*.woff2 $root/web/(site|amiga|msx)/img/*.(avif|jpg|svg|webp) $work/game/flowers/*.svg; do
    name=${file#$root/web/(site|amiga|msx)/}
    print "  \"${name/#$work\/game/img}\": \"$(fingerprint < $file)\","
  done
  print '  "stats.js": "STATS"'
  print '}'
}

# Builds the files to publish in $work/site, $work/amiga and $work/msx, with the downloads given.
# Cloudflare Pages serves play.html at /play.
build() {
  local pages=$work/pages stats
  downloads $@
  cargo run -q --locked --manifest-path $root/Cargo.toml -p hirahira_assets -- site $work/game
  \cp -f $work/game/game.json $site/data/game.json
  python3 $root/scripts/site-plates.py $site/data/game.json $root > $work/plates.json
  \cp -f $work/plates.json $site/data/plates.json
  # The maps of the Amiga's floppies are of the disks given, if they are (ADR 0053).
  local disks=
  [[ -n ${1:-} && -e $1/hirahira.adf ]] && disks=$1
  python3 $root/scripts/amiga-plates.py $site/data/game.json $root $disks > $work/amiga-plates.json
  \cp -f $work/amiga-plates.json $site/data/amiga-plates.json
  # Those of the MSX come from the data that go in its ROM, made here again; the ROM given has the same.
  cargo run -q --locked --manifest-path $root/Cargo.toml -p hirahira_assets -- \
    msx $root/assets/art/backgrounds $root/assets/build/amiga/cells $work/msx-assets
  local rom=()
  [[ -n ${1:-} && -e $1/hirahira.rom ]] && rom=($1)
  python3 $root/scripts/msx-plates.py $site/data/game.json $root $work/msx-assets $rom > $work/msx-plates.json
  \cp -f $work/msx-plates.json $site/data/msx-plates.json
  fingerprints > $site/data/fingerprints.json
  zola --root $site build --output-dir $pages --force > $work/log || { cat $work/log >&2; return 1 }
  stats=$(fingerprint < $pages/stats/index.html)
  put() { mkdir -p ${2:h}; sed "s/stats\.js?v=STATS/stats.js?v=$stats/g" $pages/$1/index.html > $2 }
  put . $work/site/index.html
  put play $work/site/play.html
  put status $work/site/status.html
  put statistics $work/site/statistics.html
  put app $work/site/app.html
  put stats $work/site/stats.js
  \cp -f $pages/404.html $work/site/404.html
  mkdir -p $work/site/img $work/site/flowers
  # The flowers' pages, the Markdown of the pages and the files for search engines and agents, which
  # Zola writes in one page, each after a line with its name (ADR 0051).
  local flower address=https://hirahira.keepcalm.fun
  for flower in $pages/flowers/*(/:t); do
    put flowers/$flower $work/site/flowers/$flower.html
    python3 $root/scripts/site-markdown.py $work/site/flowers/$flower.html $address/flowers/$flower > $work/site/flowers/$flower.md
  done
  python3 $root/scripts/site-markdown.py $work/site/index.html $address/ > $work/site/index.md
  python3 $root/scripts/site-markdown.py $work/site/statistics.html $address/statistics > $work/site/statistics.md
  python3 $root/scripts/site-markdown.py $work/site/app.html $address/app > $work/site/app.md
  awk -v folder=$work/site '/^==> / { file = folder "/" $2; next } { print > file }' $pages/files/index.html
  \cp -Rf $work/game/flowers $work/site/img/flowers
  put amiga $work/amiga/index.html
  put amiga/play $work/amiga/play.html
  put amiga/not-found $work/amiga/404.html
  put stats $work/amiga/stats.js
  put msx $work/msx/index.html
  put msx/play $work/msx/play.html
  put msx/not-found $work/msx/404.html
  put msx/ja $work/msx/ja/index.html
  put msx/ja/play $work/msx/ja/play.html
  put stats $work/msx/stats.js
  mkdir -p $work/amiga/fonts $work/msx/fonts
  # The atlas's fonts, all but the one of the game's own page, for its two supplements (ADR 0053).
  local font
  for font in $root/web/site/fonts/(newsreader-*|hanken-grotesk|shippori-mincho).woff2; do
    \cp -f $font $work/amiga/fonts/
    \cp -f $font $work/msx/fonts/
  done
}

write() {
  build
  \rm -rf -- $root/web/site/img/flowers $root/web/site/flowers
  \cp -Rf $work/site $work/amiga $work/msx $root/web/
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
  for file in $work/(site|amiga|msx)/**/*(.); do differ $root/web/${file#$work/} $file; done
  for file in $root/web/site/img/flowers/*(.) $root/web/site/flowers/*(.); do
    [[ -e $work/${file#$root/web/} ]] || { print -u2 "${file#$root/}: no blossom uses it"; out_of_date=1 }
  done
  return $out_of_date
}

case ${1:-} in
  write) write ;;
  check) check || { print -u2 "run  make site"; exit 1 } ;;
  amiga)
    out=${2:?the folder of the site}
    build ${3:?the folder of the disks} hirahira.adf 901120 hirahira-extra.adf 901120
    \cp -Rf $work/amiga/. $out/
    ;;
  msx)
    out=${2:?the folder of the site}
    build ${3:?the folder of the ROM} hirahira.rom 1048576
    \cp -Rf $work/msx/. $out/
    ;;
  *) print -u2 "usage: site.sh write | check | amiga <folder> <disks> | msx <folder> <rom>"; exit 1 ;;
esac
