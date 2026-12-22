#!/usr/bin/env zsh
# The website's pages, assembled by Zola (issue #98, plan docs/plans/site.md) from the project in
# site/, the game's data and the files of web/site.
#
#   site.sh build <folder>   writes the pages and stats.js in <folder>
#   site.sh compare          says which pages differ from the committed ones of web/site, but for the
#                            fingerprints in the addresses; exits with 1 if any does
#
# It needs Zola 0.23 (`brew install zola`).
set -euo pipefail

root=${0:A:h:h}
site=$root/site
work=$(mktemp -d "${TMPDIR:-/tmp}/hirahira-zola.XXXXXX")
trap '\rm -rf -- "$work"' EXIT

# The first 12 digits of the SHA-256 of the standard input.
fingerprint() { shasum -a 256 | cut -c1-12 }

# The game's data, and the fingerprints of the files the pages link to: they go in the addresses, so
# that the files can be cached for a year (web/_headers). The fingerprint of stats.js, which Zola
# writes with the pages, is that of what it is made of.
data() {
  cargo run -q --locked --manifest-path $root/Cargo.toml -p hirahira_assets -- site $work/game
  \cp -f $work/game/game.json $site/data/game.json
  {
    print '{'
    for file in $root/web/site/fonts/*.woff2 $root/web/site/img/*.(webp|jpg) $work/game/flowers/*.svg; do
      name=${file#$root/web/site/}
      print "  \"${name/#$work\/game/img}\": \"$(fingerprint < $file)\","
    done
    print "  \"stats.js\": \"$(cat $site/templates/stats.js.txt $site/data/game.json | fingerprint)\""
    print '}'
  } > $site/data/fingerprints.json
}

# Writes the pages in folder $1, with the names Cloudflare Pages serves without their extension.
build() {
  data
  zola --root $site build --output-dir $work/pages --force
  mkdir -p $1
  \cp -f $work/pages/index.html $work/pages/404.html $1/
  \cp -f $work/pages/play/index.html $1/play.html
  \cp -f $work/pages/status/index.html $1/status.html
  \cp -f $work/pages/stats/index.html $1/stats.js
}

compare() {
  build $work/out
  local different=0 page
  plain() { sed -E 's/\?v=[0-9a-f]{12}/?v=/g' $1 }
  for page in index.html play.html status.html 404.html stats.js; do
    if ! diff <(plain $root/web/site/$page) <(plain $work/out/$page) > $work/diff; then
      print -u2 "$page differs from web/site/$page:"
      head -${LINES_SHOWN:-20} $work/diff | cut -c1-400 >&2
      different=1
    fi
  done
  diff -r $root/web/site/img/flowers $work/game/flowers || different=1
  return $different
}

case ${1:-} in
  build) build ${2:?a folder} ;;
  compare)
    compare
    print "the pages are the committed ones"
    ;;
  *) print -u2 "usage: site.sh build <folder> | compare"; exit 1 ;;
esac
