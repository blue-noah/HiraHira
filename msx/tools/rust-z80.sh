#!/bin/zsh
# The Rust compiler for the Z80, for the ROMs of msx/Makefile: upstream Rust has no Z80.
#
#   tools/rust-z80.sh [folder]      (default ~/.cache/hirahira/rust-z80, where the Makefile looks)
#
# Downloads our build of rust-z80 (llvm-z80/rust-z80, MIT or Apache-2.0), for a Mac with Apple silicon
# or for Linux x86-64, from the releases of blue-noah/rust-z80-builds, which builds the sources as they
# are, and checks its SHA-256. It puts in <folder>:
#
#   bin/rustc, lib/        the compiler and the core library for z80-unknown-none-elf
#   bin/elf2rel            from LLVM's objects to those of SDCC's linker
#   bin/llvm-ar            and lib/z80/z80_rt.lib, the arithmetic the compiler calls
#
# A new release is accepted only if `make core-check` still finds the reference game's fingerprint:
# llvm-z80 has open miscompilations (#179, #183).
set -eu

tag=09f8570-r1
case $(uname -sm) in
    "Darwin arm64")
        host=aarch64-apple-darwin
        sha256=df074310119e0639fe8d092a4c97209e119501b377f3dbf10dd60abafafd36af
        ;;
    "Linux x86_64")
        host=x86_64-unknown-linux-gnu
        sha256=0bdbe58b8a228a46392e0edac140b9e0b3bee4dc1c4913f1bf56004622aeafda
        ;;
    *)
        print -u2 "rust-z80.sh: only for a Mac with Apple silicon or Linux x86-64"
        exit 1
        ;;
esac

folder=${1:-$HOME/.cache/hirahira/rust-z80}
folder=${folder:A}
if [[ -f $folder/release && $(<$folder/release) == $tag ]]; then
    print "rust-z80 $tag is already in $folder"
    exit 0
fi

mkdir -p $folder
new=$(mktemp -d $folder/new.XXXXXX)
trap 'rm -rf $new' EXIT
name=rust-z80-${tag%-r*}-$host
curl -fsSL --retry 3 -o $new/$name.tar.xz \
    https://github.com/blue-noah/rust-z80-builds/releases/download/$tag/$name.tar.xz
print "$sha256  $new/$name.tar.xz" | shasum -a 256 -c -
tar -xJf $new/$name.tar.xz -C $new
rm -rf $folder/{bin,lib,licenses,commit,release}
mv $new/$name/* $folder/
print $tag > $folder/release
print "rust-z80 $tag is in $folder"
# Every build calls itself by the same version, so Cargo would mix the objects of two of them.
print "run make -C msx clean before the next make: the old objects do not fit a new compiler"
