#!/usr/bin/env zsh
# Our llc, for the game of amiga/Makefile: LLVM's, with our fixes to the m68k backend.
#
#   tools/llc.sh [folder]      (default ~/.cache/hirahira/llvm-m68k, where the Makefile looks)
#
# Downloads it, for a Mac with Apple silicon or for Linux x86-64, from the releases of
# blue-noah/llvm-m68k-builds, which has the patches and their tests, and checks its SHA-256. It puts
# in <folder> bin/llc, the patches and the license. Its LLVM is that of the nightly pinned in
# hirahira-amiga/rust-toolchain.toml: a new nightly needs a new release.
set -eu

tag=23.1.7-r1
case $(uname -sm) in
    "Darwin arm64")
        host=aarch64-apple-darwin
        sha256=6773083a3858984241cf7a284d72760973826013cbbfc98b7c687183749a0a21
        ;;
    "Linux x86_64")
        host=x86_64-unknown-linux-gnu
        sha256=f0085d4c87a75974010d451e63c78522212688476dd89f5cfddc80fec84aa4c4
        ;;
    *)
        print -u2 "llc.sh: only for a Mac with Apple silicon or Linux x86-64"
        exit 1
        ;;
esac

folder=${1:-$HOME/.cache/hirahira/llvm-m68k}
folder=${folder:A}
if [[ -f $folder/release && $(<$folder/release) == $tag ]]; then
    print "llc $tag is already in $folder"
    exit 0
fi

mkdir -p $folder
new=$(mktemp -d $folder/new.XXXXXX)
trap 'rm -rf $new' EXIT
name=llvm-m68k-${tag%-r*}-$host
curl -fsSL --retry 3 -o $new/$name.tar.xz \
    https://github.com/blue-noah/llvm-m68k-builds/releases/download/$tag/$name.tar.xz
print "$sha256  $new/$name.tar.xz" | shasum -a 256 -c -
tar -xJf $new/$name.tar.xz -C $new
rm -rf $folder/{bin,patches,LICENSE.TXT,README.md,release}
mv $new/$name/* $folder/
print $tag > $folder/release
print "llc $tag is in $folder"
