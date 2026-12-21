# The fixes to LLVM's m68k backend

Thirteen local changes to LLVM's m68k backend. The first eight are fixes. The first four were found with the Rust probe of the plan `docs/plans/amiga-port.md`, section 8: with them the core compiled for the 68030 plays in Copperline the same game as on the Mac. The fifth, the sixth, the seventh and the eighth turned up in the game, `amiga/hirahira-amiga`. The last five make the game's code faster on the 68020, where the backend wrote what the 68000 would need or worse (plan, section 10, "Status, 20 December 2026: the compiler's code for the 68020"). As the user decided, they are not to be proposed to LLVM or to Rust: they stay here.

## The base

- **Rust:** `nightly-2026-12-14`, that is rustc 1.102.0-nightly (a27f10be2 2026-12-13), the same as `amiga/rust-probe/rust-toolchain.toml`.
- **LLVM:** 23.1.7, the nightly's: commit `bd7951a39a64ff0079af1bdbe48711edb39b059f` of `rust-lang/llvm-project`, branch `rustc/23.1-2026-07-22`.

When the nightly is updated, look up the new commit (`rustc +nightly-... -vV` gives the LLVM version, the `src/llvm-project` submodule of `rust-lang/rust` gives the commit) and apply the patches again.

## The patches

| Patch | Error | New test |
| --- | --- | --- |
| `0001` | A copy between registers ends up between the compare and the branch: the `move` to a data register writes N and Z, and the branch reads the wrong flags. COPY does not declare that it writes CCR, so any pass after register allocation can put it there | `copy-preserves-ccr.mir`, `Control/copy-between-compare-and-branch.ll`; corrected the expectations of `Atomics/rmw.ll`, which contained the same error |
| `0002` | `0xFFFF` loaded into an address register with `movea.w`, which sign-extends it | `Data/load-imm.ll` |
| `0003` | `divu.l` and `divs.l` encoded with Dr = 0: with the quotient outside d0, the CPU writes the remainder to d0. The assembler text is right, the object is not | `MC/M68k/Arith/Classes/MxDiMu.s` |
| `0004` | The address of a stack object plus a register becomes the address of the object: the index is lost. It hit compiler-builtins `memcpy` with unaligned sources | `Data/frame-index-plus-register.ll` |
| `0005` | `(select (x == 0), y, -1)` becomes an OR with a mask taken from the carry of `cmp x, 1`, and the mask was made with `subx d,d`. SUBX reads X, but CMP and TST do not write it: the mask came from the carry left by an earlier addition. It hit `u32::try_from(u64).unwrap_or(u32::MAX)` in the game. Now it is `scs` plus `ext`, which read C | `Control/setcc-carry-after-cmp.ll` |
| `0006` | The pass that merges the MOVEMs on the stack put a register in the slot below the chain if it was lower than the highest register of the chain, not lower than all of them: with d2 at 4(sp) and d6 at 8(sp), d5 at 0(sp) became `movem.l %d2/%d5-%d6,(0,%sp)`, which writes d2 at 0 and d5 at 4. In the game the intuition.library base was reloaded from the slot of another value | two new cases in `CollapseMOVEM.mir` |
| `0007` | An i32 `store` of a zero-extended i16 load became a memory-to-memory `move.l`: the MOVE mm patterns accept any non-indexed load, and `isSafeStoreLoad` only looked at the chains. The `move.l` reads the two bytes after the i16 and, big-endian, puts the i16 in the high half. In the game the pair's angle, 256 in a table of i16, came back as 0x01000000: the turning flower stayed out of its column while the pair came down. Now the fold is refused if the load extends | `Data/store-of-extending-load.ll` |
| `0008` | `and.l #65535, %aN` and `ext.l %aN`, which do not exist: ANDI and EXT work only on data registers, and the encoder silently writes the data register with the same number, so the object and its disassembly look right. The pseudos that widen an i16 to i32, `MOVZXd32d16` and `MOVSXd32d16`, had an XR32 destination, so the register allocator could give them an address register, and their expansion after allocation puts the AND or the EXT on the destination. The address kept the high half of what was in the register, and the data register with the same number had its own high half rewritten. In the game it was in `World::draw`, twice, and in `World::prepare_pair`, after #59 moved the petals' spin to 32 bits to avoid it; in compiler-builtins in the `f16` and complex number functions. Now both pseudos have a DR32 destination, like the 8-bit ones: a value wanted in an address register is copied there after the widening. The machine verifier rejected the old code too | `Data/extend-i16-into-address-register.ll`; corrected the expectations of `register-spills.ll`, which contained the same error |
| `0009` | Not an error: the backend had no ADDQ, SUBQ or TST. Adding 1 to 8 was ADDI, 6 bytes for a long, a comparison with zero CMPI #0, and a pointer stepped by 4 went to a data register and back, as ADD32di was preferred to LEA. Now a plain add of −8 to 8 is ADDQ or SUBQ, in an address register too; an add or subtract whose flags are read is ADDQ or SUBQ of the same sign on a data register; a comparison with zero is TST | `Arith/add-sub-quick.ll`, `MC/M68k/Arith/Classes/MxQuick.s` |
| `0010` | Not an error: every comparison was a SUB, as X86 does, and the SUB was never turned back into a CMP when the difference was not read, so two live registers were compared with a MOVE to a scratch register and a SUB. Now it is CMP, except when a SETCC of the carry is turned back into the carry of an ADDX or SUBX: those read X, which CMP does not write. `combineADDX` and `combineSUBX` no longer take the flags of a CMP as a carry | `Control/cmp-without-sub.ll` |
| `0011` | Not an error: a comparison of two registers wanted a data register on the right, so a pointer compared with the end of its loop was copied to a data register and back each turn. Now CMPA.L when the right register is an address register, through the pseudo `CMP32xr`, expanded after register allocation | `Control/cmp-without-sub.ll`, `MC/M68k/Arith/Classes/MxQuick.s` |
| `0012` | Not an error: spills and reloads are MOVEM, which leaves the flags alone, and every one the collapser did not merge stayed a MOVEM.L of one register, 4 bytes and on the 68020 about twice the cycles of a MOVE.L. A new pass after the collapser, only when optimising, makes it MOVE.L where every path from it writes CCR before reading it, and always for a reload into an address register (MOVEA writes no flag) | `demote-movem.mir`; the pass added to `pipeline.ll` |
| `0013` | Not an error: SREM and UREM of i32 were calls to `__modsi3` and `__umodsi3`, which divide bit by bit, also on the 68020, where DIVS.L and DIVU.L are there. Now from the 68020 a remainder is a division, a multiplication and a subtraction | `Arith/rem-68020.ll` |

0001 saves CCR on the stack around the copy, with `move.w %ccr,-(%sp)` and `move.w (%sp)+,%ccr`, only if CCR is live after the copy and the destination is a data register. It is the simplest fix that is right in every case: making COPY declare that it writes CCR would touch all of codegen, and moving the copy is not always possible. It costs 2 instructions where it is needed, which is rarely.

Every new test fails with the nightly's LLVM and passes with the patches; the autogenerated tests whose code 0009–0013 change are regenerated with `update_llc_test_checks.py`, and those of 0001 and 0004–0006 keep their cases. With the patches all 183 backend tests pass (`CodeGen/M68k`, `MC/M68k`, `MC/Disassembler/M68k`), the new ones included.

`make -C amiga game` fails if llc's assembly still has an instruction of that kind: `amiga/tools/check-asm.sh` looks in the text, the only place where it shows, for `and`, `or`, `eor`, `not`, `neg`, `ext`, `clr`, `swap`, the shifts and rotations, the multiplications and the divisions with an address register as their destination.

Another one, seen on 15 December 2026 in the game and not fixed: with the small code model, rustc's, instruction selection stops with `Cannot select: store` on an in-memory add at a PC-relative address, `x[1] += y` with `x` static. The 68000 never writes to a PC-relative address, and the backend tries to merge the load, the add and the store into an `add.l` to memory. It is rustc that stops, not `llc`, which uses the large model and goes through the address register. The minimal case:

```llvm
@total = internal global [4 x i32] zeroinitializer, align 2

define void @bump(i32 %x) {
  %p = getelementptr inbounds i8, ptr @total, i32 4
  %v = load i32, ptr %p, align 2
  %s = add i32 %v, %x
  store i32 %s, ptr %p, align 2
  ret void
}
```

`llc -mtriple=m68k -mcpu=M68030 -relocation-model=static -code-model=small` stops; with `-code-model=large` it gives `move.l #total,%a0` and `add.l`/`move.l` with `(4,%a0)`. The game has no statics that are added to like this; in the measurement probes it is worked around by passing the address through `core::hint::black_box`. Seen again on 15 December 2026, compiling for the 68020: a plain store is enough, `x[8] = y`, that is `store i32 %y, ptr getelementptr inbounds (i8, ptr @x, i32 32)`. The load from the same address becomes `move.l (x+32,%pc)`, the store finds no pattern; at the address `x` without an offset the backend goes through an address register and it works. The 68000 and the 68020 behave the same way. A patch should forbid the PC-relative form as a destination in the patterns that read and write memory; it would also help rustc, which these patches do not touch.

## How to build llc

```sh
amiga/llvm-patches/build-llc.sh          # llc only
amiga/llvm-patches/build-llc.sh check    # also the test tools, and the backend tests
```

The script downloads the commit with `git fetch --depth 1`, applies the patches with `git apply`, configures with cmake and builds with ninja in `~/.cache/hirahira/llvm-m68k`, or in `LLVM_M68K`. It needs git, cmake, ninja and a C++ compiler; on the Mac `brew install cmake ninja`.

The configuration: Release with assertions, only the experimental M68k target (`-DLLVM_TARGETS_TO_BUILD= -DLLVM_EXPERIMENTAL_TARGETS_TO_BUILD=M68k`), without benchmarks, examples, documentation, zstd, libxml2 and bindings.

Then, in the `amiga/` folder:

```sh
make rust-probe-patched                    # opt-level 2, as in Cargo.toml
make rust-probe-patched RUST_OPT_LEVEL=z   # or s, 1, 3
make rust-probe-patched LLC=/path/to/llc   # another llc
```

rustc does not need to be recompiled. The target compiles with `-C save-temps`, which leaves the module's bitcode after LTO and that of compiler_builtins; our llc compiles it with the options that rustc gives its own LLVM (`-O2 -mcpu=M68030 -relocation-model=static -function-sections -data-sections -trap-unreachable -no-trap-after-noreturn`). With the original llc this chain gives the same code as rustc, function by function, and the same wrong fingerprint `367c0065`.

## Times and space

Measured on a Mac with Apple M4, 10 cores, 15 December 2026:

| What | Time | Space |
| --- | --- | --- |
| `git fetch --depth 1` of the commit | about a minute and a half | 2.8 GB of sources |
| cmake | 18 seconds | |
| llc and the test tools | 6 minutes and 53 seconds, about 57 minutes of CPU | 771 MB of build; llc weighs 83 MB |
| `build-llc.sh check` from scratch, download included | 11 minutes and 50 seconds, about 78 minutes of CPU | 2.8 GB of sources and 693 MB of build |
| llc after a change to the backend | about 5 seconds | |
| the 175 backend tests | less than 1 second | |
| `make rust-probe-patched` | about 10 seconds | |

Everything stays outside the repository, in `~/.cache`.

## In CI

The `amiga-site` job of `.github/workflows/ci.yml` builds llc with `build-llc.sh` and keeps it in the Actions cache, with the key made from the hash of the patches and of `build-llc.sh`: a new or changed patch builds it again, 26 to 27 minutes on a standard runner (19 December 2026), then a few seconds to download it. A pull request saves its own entry, which main cannot read: after the merge main builds it once more. The job then builds the game with it, so `tools/check-asm.sh` runs there too, plays the reference game and builds the disks.
