#!/usr/bin/env zsh
# Compila il nostro llc: l'LLVM del nightly fissato in amiga/rust-probe, con le correzioni del
# backend m68k di questa cartella e il solo target M68k. Lo mette in ~/.cache/hirahira/llvm-m68k,
# dove lo cerca `make rust-probe-patched` (o in LLVM_M68K). Richiede git, cmake, ninja e un
# compilatore C++. Vedi README.md.
set -euo pipefail

here=${0:A:h}
dir=${LLVM_M68K:-$HOME/.cache/hirahira/llvm-m68k}
# rust-lang/llvm-project, ramo rustc/23.1-2026-07-22: l'LLVM 23.1.7 di nightly-2026-12-14.
commit=bd7951a39a64ff0079af1bdbe48711edb39b059f

mkdir -p $dir
if [[ ! -d $dir/src/.git ]]; then
  git init -q $dir/src
  git -C $dir/src remote add origin https://github.com/rust-lang/llvm-project.git
fi
git -C $dir/src fetch -q --depth 1 origin $commit
git -C $dir/src checkout -q --force $commit
git -C $dir/src clean -qfd
git -C $dir/src apply $here/*.patch

cmake -S $dir/src/llvm -B $dir/build -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DLLVM_ENABLE_ASSERTIONS=ON \
  -DLLVM_TARGETS_TO_BUILD= \
  -DLLVM_EXPERIMENTAL_TARGETS_TO_BUILD=M68k \
  -DLLVM_INCLUDE_BENCHMARKS=OFF \
  -DLLVM_INCLUDE_EXAMPLES=OFF \
  -DLLVM_INCLUDE_DOCS=OFF \
  -DLLVM_ENABLE_ZSTD=OFF \
  -DLLVM_ENABLE_LIBXML2=OFF \
  -DLLVM_ENABLE_BINDINGS=OFF
# Con `check` compila anche gli strumenti delle prove e lancia quelle del backend m68k.
if [[ ${1:-} == check ]]; then
  ninja -C $dir/build llc llvm-mc llvm-objdump llvm-config llvm-readobj llvm-readelf FileCheck not count
  $dir/build/bin/llvm-lit -q $dir/src/llvm/test/CodeGen/M68k $dir/src/llvm/test/MC/M68k \
    $dir/src/llvm/test/MC/Disassembler/M68k
else
  ninja -C $dir/build llc
fi
print "llc: $dir/build/bin/llc"
