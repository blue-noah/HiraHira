#!/bin/zsh
# The Rust compiler for the Z80, for `make core` (msx/Makefile): upstream Rust has no Z80.
#
#   tools/rust-z80.sh [folder]      (default ~/.cache/hirahira/rust-z80, where the Makefile looks)
#
# Builds rust-z80 (llvm-z80/rust-z80, MIT or Apache-2.0) at a pinned commit, stage 1 for the Z80, on a
# Mac with Apple silicon or on Linux x86-64, and puts in <folder>:
#
#   bin/rustc, lib/        the compiler and the core library for z80-unknown-none-elf
#   bin/elf2rel            from LLVM's objects to those of SDCC's linker (from the same sources)
#   bin/llvm-ar            and lib/z80/z80_rt.lib, the arithmetic the compiler calls, both from the
#                          release of llvm-z80, checked by its SHA-256
#
# The sources and the build stay in <folder>/build, which can be deleted afterwards. The build took
# 20 minutes on a Mac on 22 December 2026. It needs Xcode's tools or g++, cmake and ninja.
#
# A new commit is accepted only if `make core-check` still finds the reference game's fingerprint:
# llvm-z80 has open miscompilations (#179, #183).
set -eu

commit=09f85704203cf15f2cd1da7f033a2ce1eb540d0d
release_tag=llvmz80-23.1.7-r1
case $(uname -sm) in
    "Darwin arm64")
        host=aarch64-apple-darwin
        host_backend=AArch64
        release=LLVM-Z80-23.1.7-r1-macOS-ARM64
        release_sha256=b9ea31b927aec9759b66998f3b25eb1a041c730b2b4706464e848f17fad36b5e
        ;;
    "Linux x86_64")
        host=x86_64-unknown-linux-gnu
        host_backend=X86
        release=LLVM-Z80-23.1.7-r1-Linux-X64
        release_sha256=a98582dcbcca0043806b2d96683d1455d6b7d6dc26623a14d67a6ee4dac9a4a2
        ;;
    *)
        print -u2 "rust-z80.sh: only for a Mac with Apple silicon or Linux x86-64"
        exit 1
        ;;
esac

folder=${1:-$HOME/.cache/hirahira/rust-z80}
folder=${folder:A}
if [[ -f $folder/commit && $(<$folder/commit) == $commit ]]; then
    print "rust-z80 $commit is already in $folder"
    exit 0
fi

build=$folder/build
source=$build/rust-z80
mkdir -p $build $folder/bin $folder/lib/z80

# The release of llvm-z80: only the archiver and the runtime.
archive=$build/$release.tar.xz
[[ -f $archive ]] || curl -fL --retry 3 -o $archive \
    https://github.com/llvm-z80/llvm-z80/releases/download/$release_tag/$release.tar.xz
print "$release_sha256  $archive" | shasum -a 256 -c -
tar -xJf $archive -C $build $release/bin/llvm-ar $release/lib/z80/z80_rt.lib
cp $build/$release/bin/llvm-ar $folder/bin/
cp $build/$release/lib/z80/z80_rt.lib $folder/lib/z80/

# The compiler.
if [[ ! -d $source/.git ]]; then
    git init -q $source
    git -C $source remote add origin https://github.com/llvm-z80/rust-z80.git
fi
git -C $source fetch -q --depth 1 origin $commit
git -C $source checkout -q $commit
cat > $source/bootstrap.toml <<TOML
change-id = "ignore"

[llvm]
download-ci-llvm = false
targets = "$host_backend"
experimental-targets = "Z80"
ninja = true
assertions = false

[rust]
deny-warnings = false
lld = false
debug = false
debuginfo-level = 0
channel = "dev"

[build]
build = "$host"
host = ["$host"]
target = ["$host", "z80-unknown-none-elf"]
extended = false
tools = []
docs = false
compiler-docs = false

[target.z80-unknown-none-elf]
optimized-compiler-builtins = false
rustflags = ["-Cllvm-args=-z80-warn-stack-align-padding=0"]
TOML
# On a CI runner Rust's build would take the settings of Rust's own CI.
(cd $source && env -u CI -u GITHUB_ACTIONS \
    ./x build --stage 1 library --target $host,z80-unknown-none-elf)
cargo build --release --manifest-path $source/src/llvm-project/z80-utils/Cargo.toml -p elf2rel \
    --target-dir $build/z80-utils
cp $build/z80-utils/release/elf2rel $folder/bin/

stage=$source/build/$host/stage1
cp $stage/bin/rustc $folder/bin/
rsync -a --delete --exclude /z80 --exclude rustlib/src --exclude rustlib/rustc-src $stage/lib/ $folder/lib/
print $commit > $folder/commit
print "rust-z80 $commit is in $folder; $build can be deleted"
# Every build calls itself by the same version, so Cargo would mix the objects of two of them.
print "run make -C msx clean before the next make: the old objects do not fit a new compiler"
