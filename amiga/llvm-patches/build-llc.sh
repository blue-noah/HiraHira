#!/usr/bin/env zsh
# Builds our llc: the LLVM of the nightly pinned in amiga/rust-probe, with the m68k backend
# patches in this folder and only the M68k target. It puts it in ~/.cache/hirahira/llvm-m68k,
# where `make rust-probe-patched` looks for it (or in LLVM_M68K). Needs git, cmake, ninja and a
# C++ compiler. See README.md.
set -euo pipefail

here=${0:A:h}
dir=${LLVM_M68K:-$HOME/.cache/hirahira/llvm-m68k}
# rust-lang/llvm-project, branch rustc/23.1-2026-07-22: the LLVM 23.1.7 of nightly-2026-12-14.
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
# With `check` it also builds the test tools and runs the m68k backend tests.
if [[ ${1:-} == check ]]; then
  ninja -C $dir/build llc llvm-mc llvm-objdump llvm-config llvm-readobj llvm-readelf FileCheck not count
  $dir/build/bin/llvm-lit -q $dir/src/llvm/test/CodeGen/M68k $dir/src/llvm/test/MC/M68k \
    $dir/src/llvm/test/MC/Disassembler/M68k
else
  ninja -C $dir/build llc
fi
print "llc: $dir/build/bin/llc"
