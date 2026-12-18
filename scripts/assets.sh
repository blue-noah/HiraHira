#!/usr/bin/env zsh
# The generated assets, from the full-quality sources to the game files (ADR 0007,
# assets/build/amiga/README.md). Used from `make`:
#
#   assets.sh masters   draws the Amiga flower masters in assets/art/amiga/masters (outside the
#                       repository, hundreds of MB) and the fonts in assets/art/amiga, and writes
#                       the masters' fingerprint in assets/art/amiga/masters.sha256; needs the GPU
#   assets.sh build     from the masters and the paintings, the Amiga assets in assets/build/amiga and
#                       the desktop backgrounds in assets/build; FROST=simple picks the simple frost
#   assets.sh check     redoes everything in a temporary folder and says which generated files no
#                       longer match rigs, paintings and code; exits with 1 if something changed
#
# The renderer gives the same bytes on the same machine; on another GPU the last bit of some
# pixels of the masters can change, and then the fingerprint and, sometimes, some assets change.
set -euo pipefail

root=${0:A:h:h}
cd $root
art=assets/art/amiga
frost=(--frost ${FROST:-retouched})

# The fingerprint of the masters in folder $1: one line per file, in order.
fingerprint() {
  (cd $1 && find masters -type f | LC_ALL=C sort | xargs shasum -a 256)
}

# The masters and the fonts in $1.
draw() {
  print "drawing the masters in $1"
  cargo run --release -q -p hirahira_render --example amiga -- $1 >/dev/null
}

# The assets from art folder $1 into folders $2 (Amiga) and $3 (desktop).
export_assets() {
  print "writing the Amiga assets in $2"
  cargo run --release -q -p hirahira_assets -- amiga $1 $2 $frost
  print "writing the desktop backgrounds in $3"
  cargo run --release -q -p hirahira_assets -- $1 $3
}

case ${1:-} in
  masters)
    draw $art
    fingerprint $art > $art/masters.sha256
    print "fingerprint in $art/masters.sha256"
    ;;
  build)
    if [[ ! -f $art/masters/masters.txt ]]; then
      print -u2 "error: the masters in $art/masters are missing: run make masters first"
      exit 1
    fi
    if ! fingerprint $art | cmp -s - $art/masters.sha256; then
      print -u2 "warning: the masters in $art/masters do not match the fingerprint $art/masters.sha256"
    fi
    export_assets assets/art assets/build/amiga assets/build
    ;;
  check)
    tmp=$(mktemp -d "${TMPDIR:-/tmp}/hirahira-assets.XXXXXX")
    trap 'rm -rf -- "$tmp"' EXIT
    mkdir -p $tmp/art/amiga $tmp/build/amiga
    rsync -a --exclude masters --exclude masters.sha256 $art/ $tmp/art/amiga/
    ln -s $root/assets/art/backgrounds $tmp/art/backgrounds
    draw $tmp/art/amiga
    export_assets $tmp/art $tmp/build/amiga $tmp/build
    changed=()
    for file in $art/font-*(N); do
      cmp -s $file $tmp/art/amiga/${file:t} || changed+=($file)
    done
    fingerprint $tmp/art/amiga | cmp -s - $art/masters.sha256 || changed+=($art/masters.sha256)
    for file in $tmp/build/amiga/**/*(.N) $tmp/build/*.qoi(N); do
      kept=assets/build/${file#$tmp/build/}
      cmp -s $file $kept || changed+=($kept)
    done
    orphans=()
    for file in assets/build/amiga/**/*(.N); do
      [[ ${file:t} == README.md || -e $tmp/build/${file#assets/build/} ]] || orphans+=($file)
    done
    for file in $orphans; do
      print "no source in the repository, not checked: $file"
    done
    if (( ${#changed} )); then
      print "no longer match rigs, paintings and code (make assets redoes them):"
      print -l -- "  "${^changed}
      exit 1
    fi
    print "the generated assets match rigs, paintings and code"
    ;;
  *)
    print -u2 "usage: assets.sh masters|build|check"
    exit 2
    ;;
esac
