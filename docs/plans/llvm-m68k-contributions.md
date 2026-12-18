# Contributions to LLVM's m68k backend

The errors in LLVM's m68k backend found while porting HiraHira to the Amiga 1200 (ADR 0024, `docs/plans/amiga-port.md`). We want to propose them to LLVM in the future.

**For now no issue and no PR is opened**, neither towards LLVM nor towards Rust: it is the user's decision, and it holds until they say to go ahead.

The technical details, the minimal cases and the way to build `llc` are in `amiga/llvm-patches/README.md`. This file keeps the list and the status of the contribution.

## The base

- **LLVM:** 23.1.7, the one of Rust `nightly-2026-12-14`.
- **Fork:** `rust-lang/llvm-project`, commit `bd7951a39a64ff0079af1bdbe48711edb39b059f`.
- **Target:** `m68k-unknown-none-elf`, `-mcpu=M68030`.
- **How we found them:** all with the fingerprint of the reference game. On the Mac it is `8007f19c`, and on the Amiga it must give the same.

## Fixed by us, with a patch and a lit test

| # | Patch | Part of the backend | Error | Lit test | Found by |
| --- | --- | --- | --- | --- | --- |
| 1 | `0001-M68k-Keep-CCR-live-across-register-copies.patch` | `M68kInstrInfo::copyPhysReg` | A `move` to a data register ends up between the compare and the branch and rewrites N and Z. COPY does not declare that it writes CCR | `copy-preserves-ccr.mir`, `Control/copy-between-compare-and-branch.ll`; expectations of `Atomics/rmw.ll` corrected | `checked_add_signed` in the field geometry |
| 2 | `0002-M68k-Load-0x8000-0xFFFF-into-address-registers-in-fu.patch` | constant selection | `0xFFFF` goes into an address register with `movea.w`, which sign-extends it to `0xFFFFFFFF` | `Data/load-imm.ll` | the same case |
| 3 | `0003-M68k-Encode-DIVS.L-and-DIVU.L-with-Dr-equal-to-Dq.patch` | MC encoder | `divu.l` and `divs.l` encoded with Dr = 0 instead of Dq: the remainder ends up in d0. The assembler text is right, the object is not. The disassembler ignores Dr too, and is not fixed | `MC/M68k/Arith/Classes/MxDiMu.s` | fingerprint of the game |
| 4 | `0004-M68k-Keep-the-index-beside-a-frame-index-in-addresse.patch` | `matchADD` in `M68kISelDAGToDAG.cpp` | A stack object plus a register becomes just the object: the index is lost | `Data/frame-index-plus-register.ll` | compiler-builtins `memcpy`, random generator |
| 5 | `0005-M68k-Read-the-carry-with-scs-not-subx-for-SETCC_CARR.patch` | `SETCC_CARRY` | The mask from the carry is made with `subx d,d`, which reads X, but CMP and TST do not write X. Now `scs` plus `ext` | `Control/setcc-carry-after-cmp.ll` | `u32::try_from(u64).unwrap_or(u32::MAX)` |
| 6 | `0006-M68k-Collapse-a-MOVEM-downwards-only-below-every-reg.patch` | CollapseMOVEM pass | A register goes below the chain if it is lower than the highest one, instead of lower than all of them: the saved values get swapped | two cases in `CollapseMOVEM.mir` | wrong intuition.library base, jump to 0-612 |
| 7 | `0007-M68k-Do-not-fold-an-extending-load-into-a-memory-mov.patch` | `isSafeStoreLoad`, MOVE mm pattern | An i32 `store` of an extended i16 becomes a memory-to-memory `move.l`: it reads 2 bytes too many and, big-endian, puts the i16 in the high half | `Data/store-of-extending-load.ll` | pair out of its column: angle 256 becomes 0x01000000 |

With the seven patches all 177 backend tests pass (`CodeGen/M68k`, `MC/M68k`, `MC/Disassembler/M68k`).

## Found and not fixed

| # | Error | Where it shows up | Idea for the fix |
| --- | --- | --- | --- |
| 8 | `and.l #imm, %aN`: ANDI does not exist on address registers, and the encoder silently turns it into an AND on `%dN` | compiler-builtins `f16` and complex number functions | exclude address registers from the logical patterns with an immediate, or go through a data register |
| 9 | `ext.l %a0`: EXT exists only on data registers, and it becomes `ext.l %d0` | a sign-extended i16 that ended up in an address register, only in debug code | same family as 8: register classes too wide in the patterns |
| 10 | `Cannot select: store` for an in-memory add at a PC-relative address (`x[1] += y`, with `x` static), with rustc's small code model; a plain store is enough too, `x[8] = y` (15 December 2026, 68020) | measurement probes; worked around with `black_box` | forbid the PC-relative form as a destination in the patterns that read and write memory |

Errors 8 and 9 are instructions that do not exist and that the encoder accepts anyway. It is worth also proposing a check in the encoder that rejects an address register where the instruction wants a data register: it would have found both at once.

To look for them in our code: in the final assembly, `ext`, `and`, `or`, `eor`, `not` and `neg` with an address register as the destination.

## Before contributing

1. Redo the patches on the mainline LLVM of the moment, not on Rust's fork, and check whether someone has already fixed them.
2. One PR per error, each with its lit test, which must fail before and pass after.
3. For 8, 9 and 10, write the minimal IR case and the fix first.
4. Check LLVM's contribution rules: reviewers of the M68k backend, message format, any use of artificial intelligence tools.
5. When the fixes reach a Rust nightly, remove our patches one at a time, always checking the fingerprint of the reference game.
