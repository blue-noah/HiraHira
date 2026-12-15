#!/usr/bin/env zsh
# Compila HiraHira per il browser in web/dist.
# Richiede il target wasm32-unknown-unknown e wasm-bindgen-cli della stessa versione del crate
# wasm-bindgen in Cargo.lock. Se c'è wasm-opt (binaryen), riduce il wasm con -Oz; senza, il
# pacchetto funziona ma pesa di più. Con HIRAHIRA_WASM_OPT=required la sua mancanza è un errore,
# come in CI. Gli sfondi non sono nel wasm: si copiano accanto al gioco in web/dist/backgrounds,
# tutti quelli in assets/build/web, uno per stagione di ogni arena, e il loro contenuto dà la
# versione nel loro indirizzo (ADR 0017 e 0022).
set -euo pipefail

root=${0:A:h:h}
out=$root/web/dist
target=${CARGO_TARGET_DIR:-$root/target}
backgrounds=($root/assets/build/web/*.webp)

if (( ! $+commands[wasm-opt] )) && [[ ${HIRAHIRA_WASM_OPT:-} == required ]]; then
  print -u2 "errore: wasm-opt non trovato, ma HIRAHIRA_WASM_OPT=required"
  exit 1
fi

# La versione degli sfondi cambia quando cambia un dipinto: il gioco la mette nel loro indirizzo,
# e il browser può tenerli in cache per sempre (web/_headers).
export HIRAHIRA_BACKGROUNDS_VERSION=$(cat $backgrounds | shasum -a 256 | cut -c1-12)

cargo build --profile web --locked --package hirahira --target wasm32-unknown-unknown --manifest-path $root/Cargo.toml
rm -rf $out
wasm-bindgen --target web --no-typescript --out-dir $out \
  $target/wasm32-unknown-unknown/web/hirahira.wasm

wasm=$out/hirahira_bg.wasm
if (( $+commands[wasm-opt] )); then
  # -Oz toglie anche la sezione dei nomi: gli errori in console mostrano indici, non funzioni.
  wasm-opt -Oz $wasm -o $wasm.opt
  mv $wasm.opt $wasm
else
  print -u2 "attenzione: wasm-opt non trovato, il wasm resta più pesante (brew install binaryen)"
fi

# Il sito: la pagina di presentazione (index.html), il gioco (play.html) e le immagini.
cp -R $root/web/site/. $out/
cp $root/web/_headers $out/
# Le lettere del menu vengono da EB Garamond: la sua licenza accompagna il gioco (ADR 0021).
mkdir -p $out/licenses
cp $root/assets/fonts/OFL.txt $out/licenses/EBGaramond-OFL.txt
# JS e wasm vanno in coppia: finiscono in una cartella con l'impronta della build, che il browser
# può tenere in cache per sempre. Solo le pagine, che li indicano, si ricontrollano a ogni visita.
version=$(cat $out/hirahira.js $wasm | shasum -a 256 | cut -c1-12)
mkdir -p $out/v/$version
mv $out/hirahira.js $wasm $out/v/$version/
sed -i.bak "s|\./hirahira\.js|/v/$version/hirahira.js|" $out/play.html
rm -f $out/play.html.bak
grep -q "/v/$version/hirahira.js" $out/play.html || { print -u2 "errore: play.html non importa ./hirahira.js"; exit 1 }
mkdir -p $out/backgrounds
cp $backgrounds $out/backgrounds/
print "pronto in $out, versione $version, sfondi $HIRAHIRA_BACKGROUNDS_VERSION ($(( $(wc -c < $out/v/$version/hirahira_bg.wasm) / 1024 )) KiB di wasm): servilo con  python3 -m http.server -d $out 8080"
