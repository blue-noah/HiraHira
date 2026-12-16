#!/usr/bin/env zsh
# Gli asset generati, dalle sorgenti nella massima qualità ai file del gioco (ADR 0007,
# assets/build/amiga/README.md). Si usa da `make`:
#
#   assets.sh masters   disegna i modelli dei fiori dell'Amiga in assets/art/amiga/masters (fuori
#                       dal repository, centinaia di MB) e i font in assets/art/amiga, e scrive
#                       l'impronta dei modelli in assets/art/amiga/masters.sha256; serve la GPU
#   assets.sh build     dai modelli e dai dipinti, gli asset dell'Amiga in assets/build/amiga e gli
#                       sfondi del desktop in assets/build; FROST=simple sceglie la brina semplice
#   assets.sh check     rifà tutto in una cartella temporanea e dice quali file generati non
#                       corrispondono più a rig, dipinti e codice; esce con 1 se qualcosa è cambiato
#
# Il renderer dà gli stessi byte sulla stessa macchina; su un'altra GPU l'ultimo bit di qualche
# pixel dei modelli può cambiare, e allora cambiano l'impronta e, a volte, qualche asset.
set -euo pipefail

root=${0:A:h:h}
cd $root
art=assets/art/amiga
frost=(--frost ${FROST:-retouched})

# L'impronta dei modelli nella cartella $1: una riga per file, in ordine.
fingerprint() {
  (cd $1 && find masters -type f | LC_ALL=C sort | xargs shasum -a 256)
}

# I modelli e i font in $1.
draw() {
  print "disegno i modelli in $1"
  cargo run --release -q -p hirahira_render --example amiga -- $1 >/dev/null
}

# Gli asset dalla cartella art $1 nelle cartelle $2 (Amiga) e $3 (desktop).
export_assets() {
  print "scrivo gli asset dell'Amiga in $2"
  cargo run --release -q -p hirahira_assets -- amiga $1 $2 $frost
  print "scrivo gli sfondi del desktop in $3"
  cargo run --release -q -p hirahira_assets -- $1 $3
}

case ${1:-} in
  masters)
    draw $art
    fingerprint $art > $art/masters.sha256
    print "impronta in $art/masters.sha256"
    ;;
  build)
    if [[ ! -f $art/masters/masters.txt ]]; then
      print -u2 "errore: mancano i modelli in $art/masters: prima make masters"
      exit 1
    fi
    if ! fingerprint $art | cmp -s - $art/masters.sha256; then
      print -u2 "attenzione: i modelli in $art/masters non sono quelli dell'impronta $art/masters.sha256"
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
      print "senza sorgente nel repository, non controllato: $file"
    done
    if (( ${#changed} )); then
      print "non corrispondono più a rig, dipinti e codice (make assets li rifà):"
      print -l -- "  "${^changed}
      exit 1
    fi
    print "gli asset generati corrispondono a rig, dipinti e codice"
    ;;
  *)
    print -u2 "uso: assets.sh masters|build|check"
    exit 2
    ;;
esac
