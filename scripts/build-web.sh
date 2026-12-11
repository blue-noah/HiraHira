#!/usr/bin/env zsh
# Compila HiraHira per il browser in web/dist.
# Richiede il target wasm32-unknown-unknown e wasm-bindgen-cli della stessa versione del crate
# wasm-bindgen in Cargo.lock.
set -euo pipefail

root=${0:A:h:h}
out=$root/web/dist

cargo build --profile web --locked --package hirahira --target wasm32-unknown-unknown --manifest-path $root/Cargo.toml
rm -rf $out
wasm-bindgen --target web --no-typescript --out-dir $out \
  $root/target/wasm32-unknown-unknown/web/hirahira.wasm
cp $root/web/index.html $out/
print "pronto in $out: servilo con  python3 -m http.server -d $out 8080"
