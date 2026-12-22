#!/bin/zsh
# An openMSX that emulates the V9968, for `make check` (msx/Makefile): upstream openMSX does not.
#
#   tools/openmsx-v9968.sh <folder>
#
# Clones buppu3's fork of openMSX (GPL-2.0, branch msx2pp) into <folder>/openMSX at the commit the
# proof was checked with, and builds it for macOS, unless it is built already. It needs Xcode's
# tools and `brew install sdl2-compat sdl2_ttf tcl-tk libpng freetype glew libogg libvorbis theora`.
# Then it writes into <folder>/home the C-BIOS machines of the fork with the V9958 changed for the
# V9968: C-BIOS_MSX2+_V9968 (60 Hz) and C-BIOS_MSX2+_EU_V9968 (50 Hz). Nothing goes outside
# <folder>, and the machines come from the fork's own files, so none of them is in the repository.
# The V9968 on a cartridge, at port 88h, needs no machine: it is the fork's extension HRA_V9968.
# It prints the two variables for make.
set -eu

folder=${1:?usage: openmsx-v9968.sh <folder>}
folder=${folder:A}
commit=aea339bed64a63d851e14747cd2422dc02a02d82
source=$folder/openMSX
app=$source/derived/$(uname -m | sed s/arm64/aarch64/)-darwin-opt/bindist/openMSX.app

if [[ ! -x $app/Contents/MacOS/openmsx ]]; then
    [[ -d $source/.git ]] || git clone --filter=blob:none -b msx2pp https://github.com/buppu3/openMSX.git $source
    git -C $source checkout -q $commit
    # Apple's clang needs more constexpr steps than the build gives it for VDPAccessSlots.cc.
    sed -i '' 's/-fconstexpr-steps=2000000$/-fconstexpr-steps=200000000/' $source/build/main.mk
    (cd $source && TCL_CONFIG=$(brew --prefix tcl-tk)/lib ./configure &&
        make -j$(sysctl -n hw.ncpu) OSX_VER=$(sw_vers -productVersion | cut -d. -f1))
fi

machines=$app/Contents/Resources/share/machines
home=$folder/home
mkdir -p $home/share/machines
for machine in C-BIOS_MSX2+ C-BIOS_MSX2+_EU; do
    # The V9968 answers on five ports, 98h-9Ch; its VRAM is always 256 KB.
    sed -e 's|<version>V9958</version>|<version>V9968</version>|' \
        -e 's|<io base="0x98" num="4" type="O"/>|<io base="0x98" num="5" type="O"/>|' \
        -e 's|<io base="0x98" num="2" type="I"/>|<io base="0x98" num="5" type="I"/>|' \
        $machines/$machine.xml > $home/share/machines/${machine}_V9968.xml
done
ln -sf $machines/cbios_*.rom $home/share/machines/
print "OPENMSX=$app/Contents/MacOS/openmsx OPENMSX_HOME=$home"
