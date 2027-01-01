#!/usr/bin/env zsh
# Builds the MSX player for the browser in the given folder: webBlueMSX+, blueMSX+ compiled to
# WebAssembly, with our page around it (msx/player/index.html), its licences and, as the GNU GPL
# asks, the complete source it was built from (player-source.tar.xz). Plan docs/plans/site.md,
# section 6.
#
# Usage: scripts/build-msx-player.sh <folder to write> [work folder]
#
# It needs git, make, Python 3.10 or later ($PYTHON, python3 by default), xz and, in PATH, the
# emcc of the Emscripten below. The work folder keeps the checkout and the objects between builds.
set -euo pipefail

emscripten=7.0.3
repository=https://github.com/fuujii256/WebBlueMSX-Plus.git
commit=7466d1f23cdacd93e3a1a6050a5a96b28c787ae5

root=${0:A:h:h}
out=${1:?the folder to write}
out=${out:A}
work=${2:-$HOME/.cache/hirahira/msx-player}
work=${work:A}
python=${PYTHON:-python3}
jobs=$(getconf _NPROCESSORS_ONLN)

[[ $(emcc --version | head -1) == *" $emscripten "* ]] || { print -u2 "Emscripten $emscripten is needed"; exit 1 }

source=$work/webbluemsx-plus-${commit:0:12}
if [[ ! -e $source/.ready ]]; then
  \rm -rf -- $source
  git init -q $source
  git -C $source fetch -q --depth 1 $repository $commit
  git -C $source checkout -q FETCH_HEAD
  git -C $source submodule --quiet update --init --depth 1
  # blueMSXnano carries the ROM of an MSX with no licence, and nothing here uses it.
  \rm -f -- $source/external/blueMSX-plus/blueMSXnano/msx.rom
  # The source, before the build patches it: the Makefile applies the patches it carries.
  tar -C $work --exclude .git -cf $source.tar ${source:t}
  touch $source/.ready
fi

make -C $source PYTHON=$python build/sources.mk > /dev/null
# The list of the sources comes from a Windows project, whose case is not always the files': the
# Makefile's own script mends it only where the file system tells the cases apart, unlike macOS's.
$python -I - $source <<'PYTHON'
import pathlib, sys
source = pathlib.Path(sys.argv[1])
listing = source / "build/sources.mk"
real = {str(path.relative_to(source)).lower(): str(path.relative_to(source))
        for path in (source / "external").rglob("*.c*")}
lines = listing.read_text().split("\n")
mended = [("  " + real.get(line.strip(" \\").lower(), line.strip(" \\")) + line[len(line.rstrip(" \\")):])
          if line.startswith("  ") else line for line in lines]
if mended != lines:
    listing.write_text("\n".join(mended))
PYTHON
make -C $source -j$jobs PYTHON=$python all > $work/build.log 2>&1 || { tail -40 $work/build.log >&2; exit 1 }

\rm -rf -- $out
mkdir -p $out
\cp -R $source/dist/. $out/
\cp -f $root/msx/player/index.html $out/index.html
# The page of the licences names the source's archive as its author publishes it.
sed 's/player-source\.zip/player-source.tar.xz/g' $source/web/licenses.html > $out/licenses/index.html

# Our own part of the player goes in the same archive, in hirahira/.
stage=$(mktemp -d)
trap '\rm -rf -- $stage' EXIT
mkdir $stage/hirahira
\cp $root/msx/player/index.html ${0:A} $stage/hirahira/
\cp $source.tar $stage/source.tar
tar -C $stage -rf $stage/source.tar hirahira
if [[ $(tar -tf $stage/source.tar) == */blueMSXnano/msx.rom* ]]; then
  print -u2 "$source.tar was made before its ROM was left out: remove $source and run again"
  exit 1
fi
xz -T0 -6 -c $stage/source.tar > $out/player-source.tar.xz

# Cloudflare Pages takes files of 25 MiB at most.
for file in $out/**/*(.); do
  [[ $(wc -c < $file) -le 26214400 ]] || { print -u2 "$file is over 25 MiB"; exit 1 }
done
print "the player is in $out"
