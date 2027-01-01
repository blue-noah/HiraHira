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

tag=23.1.7-r2
case $(uname -sm) in
    "Darwin arm64")
        host=aarch64-apple-darwin
        sha256=76c64d0b431dd4776153adcd6700c3b032bb5f5740694fca6650e06b6692dc02
        ;;
    "Linux x86_64")
        host=x86_64-unknown-linux-gnu
        sha256=d5c4acb57fbbd53063e1128f830add5f53d346625a7590a83ae160d14b8a10d1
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
