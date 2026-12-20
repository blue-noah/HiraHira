#!/bin/sh
# Fails if llc's assembly has an instruction that exists only on data registers with an address
# register as its destination: `and.l #65535, %a0` or `ext.l %a0`, for example. The 68000 family
# has no such instruction, and LLVM's encoder silently writes the data register with the same
# number instead, so the object and its disassembly look right while the program is wrong
# (amiga/llvm-patches/README.md, patch 0008). Only the assembly text shows it.
#
# Usage: amiga/tools/check-asm.sh <file.s>...
#
# Plain sh and awk: in CI it runs before the job installs zsh.
set -eu

[ $# -gt 0 ] || { echo "usage: $0 <file.s>..." >&2; exit 2; }

# The mnemonics, with or without a size, whose register destination must be a data register.
data_only='and|andi|or|ori|eor|eori|not|neg|negx|ext|extb|clr|swap|lsl|lsr|asl|asr|rol|ror|roxl|roxr|muls|mulu|divs|divu|divsl|divul'

awk -v ops="^($data_only)([.][bwl])?\$" '
  /^[^ \t.;][^ \t]*:/ { function_name = substr($1, 1, length($1) - 1) }
  /^\t[a-z]/ {
    mnemonic = $1
    if (mnemonic ~ ops && $NF ~ /^%(a[0-7]|sp|fp)$/) {
      printf "%s:%d: %s: %s\n", FILENAME, FNR, function_name, substr($0, 2)
      found++
    }
  }
  END {
    if (found) {
      printf "%d instructions with an address register where only a data register is legal\n", found
      exit 1
    }
  }
' "$@" >&2
